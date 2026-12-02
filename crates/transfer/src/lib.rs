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
//!
//! A `PUT` that is refused (a path or a size that is not allowed, or a line that is too long) still
//! comes with its data and CRC, because the senders send header, data and CRC in one go and read the
//! answer afterwards. So when the size can be read and is at most [`MAX_DISCARD`], the parser swallows
//! `size + 4` bytes and then gives one [`Event::BadLine`]: one answer for the one file. Without a
//! readable size it is a plain bad line, and the data would be read as lines (the senders check path and
//! sizes beforehand, so this is only left for a sender that does not).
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
/// The most data of a rejected `PUT` that the parser swallows. A sender that does not know about the
/// rejection has sent header, data and CRC in one go, so the data has to be thrown away, not read as
/// commands; but an absurd size (`PUT x 4000000000`) must not make the board deaf, so beyond this it is
/// a plain bad line. Twice [`MAX_FILE`]: a file that is a little too big is a plausible mistake.
pub const MAX_DISCARD: u32 = 2 * MAX_FILE;
/// Limits of the numbers in the hello line.
pub const MAX_FILES: u32 = 1000;
pub const MAX_TOTAL: u32 = 64 * 1024 * 1024;

/// CRC-32 (the one of zip and png), computed piece by piece: start with `0`, pass the result of
/// the previous call as `crc`.
pub fn crc32_update(crc: u32, data: &[u8]) -> u32 {
    let mut c = !crc;
    for &b in data {
        c = CRC_TABLE[((c ^ u32::from(b)) & 0xFF) as usize] ^ (c >> 8);
    }
    !c
}

/// The CRC of every byte value (polynomial 0xEDB88320), made at compile time: 1 KiB of flash, and one
/// table lookup per byte instead of eight rounds of shifting (every byte is summed twice on its way to
/// the card: while it arrives and when it is read back).
const CRC_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut n = 0;
    while n < 256 {
        let mut c = n as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
            k += 1;
        }
        table[n] = c;
        n += 1;
    }
    table
};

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
    /// The data and the CRC of a `PUT` that was rejected: `remaining` bytes to throw away, then one
    /// [`Event::BadLine`] (the one answer the sender is waiting for).
    Discard,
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
    /// In [`Mode::Skip`]: the line that was too long began with `PUT `, and its last word so far (a
    /// size, if it is one: then the file that follows can still be swallowed).
    skip_put: bool,
    skip_tail: Vec<u8>,
}

impl Default for Parser {
    fn default() -> Self {
        Self::new()
    }
}

impl Parser {
    pub fn new() -> Self {
        Self { mode: Mode::Line, line: Vec::new(), remaining: 0, crc: 0, trailer: [0; 4], trailer_len: 0, skip_put: false, skip_tail: Vec::new() }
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
                        let event = if self.mode == Mode::Skip { self.end_of_long_line() } else { self.command() };
                        self.line.clear();
                        if self.mode == Mode::Skip {
                            self.mode = Mode::Line;
                        }
                        // a rejected PUT: its data is next, and the one answer comes when that is swallowed
                        return (i, if self.mode == Mode::Discard { None } else { Some(event) });
                    }
                    if b == b'\r' {
                        continue;
                    }
                    if self.mode == Mode::Skip {
                        if b == b' ' {
                            self.skip_tail.clear();
                        } else if self.skip_tail.len() < 11 {
                            self.skip_tail.push(b); // (11 is more than a size has digits: a longer word is no size)
                        }
                        continue;
                    }
                    if self.line.len() >= MAX_LINE {
                        self.skip_put = self.line.starts_with(b"PUT ");
                        self.skip_tail.clear();
                        if let Some(at) = self.line.iter().rposition(|&c| c == b' ') {
                            self.skip_tail.extend_from_slice(&self.line[at + 1..]);
                        }
                        self.line.clear();
                        self.mode = Mode::Skip;
                    } else {
                        self.line.push(b);
                    }
                }
                Mode::Discard => {
                    let n = (input.len() - i).min(self.remaining as usize);
                    self.remaining -= n as u32;
                    i += n;
                    if self.remaining == 0 {
                        self.mode = Mode::Line;
                        return (i, Some(Event::BadLine));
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
        matches!(self.mode, Mode::Data | Mode::Trailer | Mode::Discard)
    }

    /// Start swallowing the data of a rejected `PUT` of `size` bytes (and its CRC). Nothing happens when
    /// the size is beyond [`MAX_DISCARD`]: then it stays a plain bad line.
    fn discard(&mut self, size: u32) {
        if size <= MAX_DISCARD {
            self.mode = Mode::Discard;
            self.remaining = size + 4;
        }
    }

    /// The end of a line that was too long: a bad line, and if it was a `PUT` whose last word is a size,
    /// the file behind it is swallowed (a line cannot be too long for the path alone to be wrong).
    fn end_of_long_line(&mut self) -> Event {
        let tail = core::mem::take(&mut self.skip_tail);
        if self.skip_put && !tail.is_empty() && tail.len() <= 10 && tail.iter().all(u8::is_ascii_digit) {
            if let Some(size) = core::str::from_utf8(&tail).ok().and_then(|s| s.parse::<u32>().ok()) {
                self.discard(size);
            }
        }
        self.skip_put = false;
        Event::BadLine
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
                // a PUT whose size can be read but whose path or size is not allowed: the sender has sent
                // the data already, so swallow it and answer once (instead of reading it as commands)
                Some(size) => {
                    self.discard(size);
                    Event::BadLine
                }
                None => Event::BadLine,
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
