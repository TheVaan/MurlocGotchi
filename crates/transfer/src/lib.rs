//! The protocol that puts the asset files on the SD card over the USB serial line, without taking
//! the card out. `no_std`, no hardware: the firmware feeds the bytes it receives into a [`Parser`]
//! and acts on the events; the computer side (a Python tool, the installer page) speaks the same
//! protocol.
//!
//! The computer sends, the board answers with one text line per command:
//!
//! ```text
//! MGXFER1 <files> <bytes>\n     hello: how many files and bytes will follow (for the progress)
//!                               -> MGOK 1\n   (or MGNOCARD\n if there is no usable card)
//! PUT <path> <size>\n           a file follows: <size> raw bytes, then the CRC-32 of them (4 bytes,
//!                               little endian)
//!                               -> OK\n       (written, read back and checked)
//!                               -> ERR <reason>\n
//! DONE\n                        all files sent; the board restarts to read the card again
//! ABORT\n                       stop (the board restarts too)
//! ```
//!
//! A line that starts with a lowercase letter and is plain printable text is no transfer command
//! but a line for the developer console of the game (`level 5`, see `murlocgotchi_ui::console`):
//! it gives [`Event::Console`]. The protocol commands are all capitals, so the two never mix.
//!
//! Paths are lowercase 8.3 names with at most one folder out of [`FOLDERS`] (`bg/a0d.mgi`), so a
//! transfer can never write anywhere else on the card. Everything is bounded: a line has at most
//! [`MAX_LINE`] bytes, a file at most [`MAX_FILE`], and garbage never gets the parser stuck: a bad
//! line gives [`Event::BadLine`] and the next good one is understood again.
#![cfg_attr(not(test), no_std)]

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;
use core::ops::Range;

/// The protocol version in the answer to the hello.
pub const VERSION: u8 = 1;
/// The first word of the hello line.
pub const HELLO: &str = "MGXFER1";
/// The folders files may go to (the asset folders, see docs/planung/07-platzhalter-assets.md).
pub const FOLDERS: [&str; 5] = ["bg", "spr", "icons", "snd", "font"];
/// Longest command line (without the line break).
pub const MAX_LINE: usize = 80;
/// Largest file the board takes (the biggest placeholder file is 0.43 MB).
pub const MAX_FILE: u32 = 4 * 1024 * 1024;
/// Limits of the numbers in the hello line.
pub const MAX_FILES: u32 = 1000;
pub const MAX_TOTAL: u32 = 64 * 1024 * 1024;

/// CRC-32 (the one of zip and png), computed piece by piece: start with `0`, pass the result of
/// the previous call as `crc`.
pub fn crc32_update(crc: u32, data: &[u8]) -> u32 {
    let mut c = !crc;
    for &b in data {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
        }
    }
    !c
}

/// Whether `path` is a file name the board accepts: `folder/name.ext`, the folder one of
/// [`FOLDERS`], the name 1 to 8 characters of `a-z 0-9 _`, the extension 1 to 3 of `a-z 0-9`.
pub fn valid_path(path: &str) -> bool {
    let Some((folder, file)) = path.split_once('/') else { return false };
    if !FOLDERS.contains(&folder) {
        return false;
    }
    let Some((name, ext)) = file.split_once('.') else { return false };
    let ok = |s: &str, max: usize, underscore: bool| {
        (1..=max).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || (underscore && b == b'_'))
    };
    ok(name, 8, true) && ok(ext, 3, false)
}

/// What the parser found in the bytes so far.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// The computer says hello and announces what follows.
    Hello { files: u32, bytes: u32 },
    /// A file starts: its data follows as [`Event::Data`] pieces.
    Put { path: String, size: u32 },
    /// A piece of the file: the bytes `range` of the slice that was passed to [`Parser::feed`].
    Data(Range<usize>),
    /// The file is complete. `crc_ok`: the CRC the computer sent matches the data received.
    End { crc_ok: bool },
    Done,
    Abort,
    /// A line for the developer console: lowercase start, printable ASCII (see the module text).
    Console(String),
    /// A line that is no command, too long, or has bad values (also the garbage a serial line can
    /// carry before the first command).
    BadLine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Collecting a command line.
    Line,
    /// Throwing away the rest of a line that was too long.
    Skip,
    /// File data, `remaining` bytes to come.
    Data,
    /// The four bytes of the CRC after the data.
    Trailer,
}

pub struct Parser {
    mode: Mode,
    line: Vec<u8>,
    remaining: u32,
    crc: u32,
    trailer: [u8; 4],
    trailer_len: usize,
}

impl Default for Parser {
    fn default() -> Self {
        Self::new()
    }
}

impl Parser {
    pub fn new() -> Self {
        Self { mode: Mode::Line, line: Vec::new(), remaining: 0, crc: 0, trailer: [0; 4], trailer_len: 0 }
    }

    /// Process `input` from its start until an event happens or the input is used up. Returns the
    /// number of bytes consumed and the event, if any; call again with the rest
    /// (`&input[consumed..]`) until everything is consumed. File data is not copied: the event
    /// names the range of `input` that holds it.
    pub fn feed(&mut self, input: &[u8]) -> (usize, Option<Event>) {
        let mut i = 0;
        while i < input.len() {
            match self.mode {
                Mode::Line | Mode::Skip => {
                    let b = input[i];
                    i += 1;
                    if b == b'\n' {
                        let event = if self.mode == Mode::Skip { Event::BadLine } else { self.command() };
                        self.line.clear();
                        if self.mode == Mode::Skip {
                            self.mode = Mode::Line;
                        }
                        return (i, Some(event));
                    }
                    if b == b'\r' || self.mode == Mode::Skip {
                        continue;
                    }
                    if self.line.len() >= MAX_LINE {
                        self.line.clear();
                        self.mode = Mode::Skip;
                    } else {
                        self.line.push(b);
                    }
                }
                Mode::Data => {
                    let n = (input.len() - i).min(self.remaining as usize);
                    self.crc = crc32_update(self.crc, &input[i..i + n]);
                    self.remaining -= n as u32;
                    let range = i..i + n;
                    i += n;
                    if self.remaining == 0 {
                        self.mode = Mode::Trailer;
                        self.trailer_len = 0;
                    }
                    return (i, Some(Event::Data(range)));
                }
                Mode::Trailer => {
                    self.trailer[self.trailer_len] = input[i];
                    self.trailer_len += 1;
                    i += 1;
                    if self.trailer_len == 4 {
                        self.mode = Mode::Line;
                        let crc_ok = u32::from_le_bytes(self.trailer) == self.crc;
                        return (i, Some(Event::End { crc_ok }));
                    }
                }
            }
        }
        (i, None)
    }

    /// The CRC of the file data received so far (for the check after the file).
    pub fn crc(&self) -> u32 {
        self.crc
    }

    /// Whether the parser is in the middle of a file (data or the CRC after it).
    pub fn in_file(&self) -> bool {
        matches!(self.mode, Mode::Data | Mode::Trailer)
    }

    fn command(&mut self) -> Event {
        let Ok(text) = core::str::from_utf8(&self.line) else { return Event::BadLine };
        let mut words = text.split(' ');
        let (Some(cmd), a, b, rest) = (words.next(), words.next(), words.next(), words.next()) else { return Event::BadLine };
        let number = |s: Option<&str>| s.filter(|s| !s.is_empty() && s.len() <= 10 && s.bytes().all(|c| c.is_ascii_digit())).and_then(|s| s.parse::<u32>().ok());
        match (cmd, a, b, rest) {
            (HELLO, _, _, None) => match (number(a), number(b)) {
                (Some(files), Some(bytes)) if files <= MAX_FILES && bytes <= MAX_TOTAL => Event::Hello { files, bytes },
                _ => Event::BadLine,
            },
            ("PUT", Some(path), _, None) => match number(b) {
                Some(size) if size <= MAX_FILE && valid_path(path) => {
                    let path = String::from(path);
                    self.crc = 0;
                    self.remaining = size;
                    self.mode = if size == 0 { Mode::Trailer } else { Mode::Data };
                    self.trailer_len = 0;
                    Event::Put { path, size }
                }
                _ => Event::BadLine,
            },
            ("DONE", None, None, None) => Event::Done,
            ("ABORT", None, None, None) => Event::Abort,
            _ if text.starts_with(|c: char| c.is_ascii_lowercase()) && text.bytes().all(|c| (0x20..0x7F).contains(&c)) => Event::Console(String::from(text.trim_end())),
            _ => Event::BadLine,
        }
    }
}

#[cfg(test)]
mod tests;
