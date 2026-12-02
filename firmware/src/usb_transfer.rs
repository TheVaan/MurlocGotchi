//! Copy asset files to the SD card over the USB serial line, without taking the card out.
//!
//! The game loop calls [`UsbLink::poll_hello`] every pass. When the computer says hello (see
//! `crates/transfer` for the protocol), the game saves and hands over to [`run`], which takes the
//! USB line and the card for the whole transfer, shows a progress screen and writes every file
//! (checked with a CRC while it arrives and once more when it is read back from the card). When
//! the computer says it is done, the board restarts, because the game reads the card only at
//! the start.
use crate::display::{Display, Rect};
use crate::sd::{SdFiles, SdWriter};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use esp_hal::{
    delay::Delay,
    peripherals::USB_DEVICE,
    time::Instant,
    usb_serial_jtag::{UsbSerialJtag, UsbSerialJtagRx},
    Blocking,
};
use murlocgotchi_core::Language;
use murlocgotchi_transfer::{Event, Parser, VERSION};
use murlocgotchi_ui::{Framebuffer, TransferScreen, TransferStatus, TransferView, PROGRESS_AREA, PULSE_AREA};

/// If nothing arrives for this long during a transfer, the computer is gone: restart.
const IDLE_MS: u64 = 30_000;
/// Data is collected to this size before it is written to the card (bigger writes are faster).
const WRITE_CHUNK: usize = 16 * 1024;
/// The progress bar is redrawn at most this often ...
const PROGRESS_MS: u64 = 250;
/// ... and the pulse of the rune this often.
const PULSE_MS: u64 = 100;

/// The receiving end of the USB serial line (sending goes through `esp_println`, which the log
/// uses as well).
pub struct UsbLink {
    rx: UsbSerialJtagRx<'static, Blocking>,
    parser: Parser,
    /// Lines for the developer console that arrived and are not answered yet.
    console: Vec<String>,
}

impl UsbLink {
    pub fn new(usb: USB_DEVICE<'static>) -> Self {
        let (rx, _tx) = UsbSerialJtag::new(usb).split();
        Self { rx, parser: Parser::new(), console: Vec::new() }
    }

    /// Look at what arrived since the last call (never blocks). `Some((files, bytes))` when the
    /// computer said hello and wants to copy that much.
    pub fn poll_hello(&mut self) -> Option<(u32, u32)> {
        let mut buf = [0u8; 64];
        let n = self.rx.drain_rx_fifo(&mut buf);
        let mut hello = None;
        let mut rest = &buf[..n];
        while !rest.is_empty() {
            let (used, event) = self.parser.feed(rest);
            match event {
                Some(Event::Hello { files, bytes }) => hello = Some((files, bytes)),
                // a few at most: a console is typed by a person
                Some(Event::Console(line)) if self.console.len() < 4 => self.console.push(line),
                _ => {}
            }
            rest = &rest[used..];
        }
        if self.parser.in_file() {
            self.parser = Parser::new(); // a file without a hello before it: not ours
        }
        hello
    }
}

impl UsbLink {
    /// The oldest console line that arrived and was not taken yet.
    pub fn take_console(&mut self) -> Option<String> {
        if self.console.is_empty() {
            None
        } else {
            Some(self.console.remove(0))
        }
    }
}

fn now_ms() -> u64 {
    Instant::now().duration_since_epoch().as_millis()
}

/// One line to the computer, in one write (a fragmented write can lose bytes over USB/IP).
pub(crate) fn reply(text: &str) {
    let line = format!("{text}\n");
    esp_println::print!("{}", line);
}

/// Which part of the screen to draw and send.
#[derive(Clone, Copy)]
enum Part {
    All,
    Progress,
    Pulse,
}

fn show(screen: &mut TransferScreen, disp: &mut Display, lang: Language, view: &TransferView, text: &str, now_ms: u64, part: Part) {
    let view = TransferView { text, ..*view };
    {
        let mut fb = Framebuffer::over(disp.fb(), true);
        match part {
            Part::All => screen.draw(&mut fb, lang, &view, now_ms),
            Part::Progress => screen.draw_progress(&mut fb, lang, &view),
            Part::Pulse => screen.draw_pulse(&mut fb, now_ms),
        }
    }
    let _ = match part {
        Part::All => disp.flush(),
        Part::Progress => disp.flush_rect(Rect::new(PROGRESS_AREA.x, PROGRESS_AREA.y, PROGRESS_AREA.w, PROGRESS_AREA.h)),
        Part::Pulse => disp.flush_rect(Rect::new(PULSE_AREA.x, PULSE_AREA.y, PULSE_AREA.w, PULSE_AREA.h)),
    };
}

/// Take part in a transfer until the computer is done (then the board restarts and this does not
/// return). Returns only if there is no usable card: the computer is told and the game goes on.
pub fn run(link: &mut UsbLink, sd: &mut Option<SdFiles>, files: u32, bytes: u32, disp: &mut Display, lang: Language, delay: &Delay) {
    let mut text = String::new(); // why it failed (shown under the bar)
    let mut screen = TransferScreen::new();
    let mut view = TransferView { status: TransferStatus::Working, files_done: 0, files_total: files, bytes_done: 0, bytes_total: bytes, text: "" };
    let Some(sd) = sd.as_mut() else {
        reply("MGNOCARD");
        view.status = TransferStatus::Failed;
        text.push_str("no sd card");
        show(&mut screen, disp, lang, &view, &text, now_ms(), Part::All);
        delay.delay_millis(3000);
        return;
    };
    reply(&format!("MGOK {VERSION}"));
    show(&mut screen, disp, lang, &view, &text, now_ms(), Part::All);

    let mut parser = core::mem::take(&mut link.parser);
    let mut buf = [0u8; 256];
    let mut wbuf: Vec<u8> = Vec::with_capacity(WRITE_CHUNK + 256);
    let mut writer: Option<SdWriter> = None;
    let mut current = String::new();
    let mut size = 0u32;
    let mut failed: Option<&'static str> = None;
    let (mut last_rx, mut last_draw, mut last_pulse) = (now_ms(), now_ms(), now_ms());
    // where the time of the current file went (milliseconds), reported with the OK
    let (mut file_start, mut sd_us, mut draw_us) = (now_ms(), 0u64, 0u64);

    // A failure: tell the computer, show the reason (the game stays in the transfer, the computer
    // decides whether to go on or to stop).
    macro_rules! fail {
        ($why:expr) => {{
            let why: &'static str = $why;
            failed = Some(why);
            reply(&format!("ERR {why}"));
            view.status = TransferStatus::Failed;
            text.clear();
            text.push_str(why);
            show(&mut screen, disp, lang, &view, &text, now_ms(), Part::All);
        }};
    }
    // Write what is collected so far.
    macro_rules! flush_chunk {
        () => {{
            if let Some(w) = writer.as_ref() {
                if failed.is_none() && !wbuf.is_empty() {
                    let t = Instant::now();
                    if sd.write(w, &wbuf).is_err() {
                        failed = Some("write");
                    }
                    sd_us += t.elapsed().as_micros();
                }
            }
            wbuf.clear();
        }};
    }

    loop {
        let n = link.rx.drain_rx_fifo(&mut buf);
        let now = now_ms();
        if n == 0 {
            if now.saturating_sub(last_rx) > IDLE_MS {
                // The computer is gone, perhaps in the middle of a file. The card library has emptied the file
                // when it was created, so a file that is left open would be there as an empty file after the
                // restart (it counts as present and cannot be read): close it and delete it, like every
                // other failed file. (embedded-sdmmc 0.10 has no rename, so the file is not written under
                // a temporary name and renamed after the check; see docs/HANDOVER.md.)
                if let Some(w) = writer.take() {
                    sd.discard(w, &current);
                }
                view.status = TransferStatus::Failed;
                text.clear();
                text.push_str("timeout");
                show(&mut screen, disp, lang, &view, &text, now, Part::All);
                delay.delay_millis(1500);
                esp_hal::system::software_reset();
            }
            if now.saturating_sub(last_pulse) >= PULSE_MS {
                last_pulse = now;
                show(&mut screen, disp, lang, &view, &text, now, Part::Pulse);
            }
            delay.delay_micros(50);
            continue;
        }
        last_rx = now;
        let mut rest = &buf[..n];
        while !rest.is_empty() {
            let (used, event) = parser.feed(rest);
            match event {
                None => {}
                // A hello that is asked again (the sender repeats it until it gets an answer) is answered while
                // no file is open; a stray MGOK in the middle of a file would be taken for its answer. (The parser
                // gives a Hello only between two files, so this is a second line of defence: the senders skip
                // MGOK while they wait for the answer to a file, which also works with firmware without this.)
                Some(Event::Hello { .. }) => {
                    if writer.is_none() {
                        reply(&format!("MGOK {VERSION}"));
                    }
                }
                Some(Event::Put { path, size: s }) => {
                    failed = None;
                    view.status = TransferStatus::Working;
                    current = path;
                    size = s;
                    wbuf.clear();
                    (file_start, sd_us, draw_us) = (now, 0, 0);
                    writer = match sd.create(&current) {
                        Ok(w) => Some(w),
                        Err(_) => {
                            failed = Some("create");
                            None
                        }
                    };
                    text.clear();
                    last_draw = now;
                }
                Some(Event::Data(range)) => {
                    let data = &rest[range];
                    view.bytes_done += data.len() as u32;
                    if writer.is_some() && failed.is_none() {
                        wbuf.extend_from_slice(data);
                        if wbuf.len() >= WRITE_CHUNK {
                            flush_chunk!();
                        }
                    }
                    if now.saturating_sub(last_draw) >= PROGRESS_MS {
                        last_draw = now;
                        let t = Instant::now();
                        show(&mut screen, disp, lang, &view, &text, now, Part::Progress);
                        draw_us += t.elapsed().as_micros();
                    }
                    if now.saturating_sub(last_pulse) >= PULSE_MS {
                        last_pulse = now;
                        let t = Instant::now();
                        show(&mut screen, disp, lang, &view, &text, now, Part::Pulse);
                        draw_us += t.elapsed().as_micros();
                    }
                }
                Some(Event::End { crc_ok }) => {
                    flush_chunk!();
                    match writer.take() {
                        Some(w) if failed.is_none() => {
                            if sd.finish(w).is_err() {
                                sd.delete(&current);
                                fail!("close");
                            } else if !crc_ok {
                                sd.delete(&current);
                                fail!("crc");
                            } else {
                                let t = Instant::now();
                                let checked = sd.crc_of(&current);
                                let verify_ms = t.elapsed().as_millis();
                                match checked {
                                    Ok((crc, len)) if crc == parser.crc() && len == size => {
                                        view.files_done += 1;
                                        // where the time went: the whole file, writing to the card,
                                        // drawing, reading back (the rest is waiting for the data)
                                        reply(&format!("OK total={} sd={} draw={} verify={}", now_ms() - file_start, sd_us / 1000, draw_us / 1000, verify_ms));
                                        last_draw = now_ms();
                                        show(&mut screen, disp, lang, &view, &text, last_draw, Part::Progress);
                                    }
                                    _ => {
                                        sd.delete(&current);
                                        fail!("verify");
                                    }
                                }
                            }
                        }
                        Some(w) => {
                            sd.discard(w, &current);
                            fail!(failed.unwrap_or("write"));
                        }
                        None => fail!(failed.unwrap_or("create")),
                    }
                }
                Some(Event::Done) => {
                    reply("OK");
                    view.status = TransferStatus::Done;
                    text.clear();
                    show(&mut screen, disp, lang, &view, &text, now_ms(), Part::All);
                    delay.delay_millis(1500);
                    esp_hal::system::software_reset();
                }
                Some(Event::Abort) => {
                    reply("OK");
                    esp_hal::system::software_reset();
                }
                Some(Event::BadLine) => reply("ERR bad"),
                // the console waits while files are being copied
                Some(Event::Console(_)) => reply("busy: copying files"),
            }
            rest = &rest[used..];
        }
    }
}
