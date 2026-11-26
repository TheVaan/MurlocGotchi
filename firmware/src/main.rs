//! Phase 0 hardware spike (work in progress).
//!
//! Step 1/2 only: boot, USB log, PSRAM heap and the 434 KB framebuffer allocation.
//! The remaining steps (PMU, QSPI display, touch, audio, SD, ...) are tracked in
//! docs/HANDOVER.md. Driver logic that does not depend on the chip lives in
//! `crates/hw-drivers` and is covered by host unit tests.
#![no_std]
#![no_main]

extern crate alloc;

use alloc::vec::Vec;
use core::fmt::Write;
use esp_backtrace as _;
use esp_hal::{main, time::Instant};
use murlocgotchi_hw_drivers::co5300::{HEIGHT, WIDTH};

esp_bootloader_esp_idf::esp_app_desc!();

/// Fixed-size line buffer so a status line goes out in a single write.
///
/// Over USB/IP the USB-Serial-JTAG FIFO is drained slowly and fragmented
/// `println!` output loses bytes; one `write_str` per line survives.
struct Line {
    buf: [u8; 96],
    len: usize,
}

impl Line {
    fn new() -> Self {
        Self { buf: [0; 96], len: 0 }
    }

    fn emit(&self) {
        if let Ok(s) = core::str::from_utf8(&self.buf[..self.len]) {
            esp_println::print!("{}", s);
        }
    }
}

impl Write for Line {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let n = s.len().min(self.buf.len() - self.len);
        self.buf[self.len..self.len + n].copy_from_slice(&s.as_bytes()[..n]);
        self.len += n;
        Ok(())
    }
}

#[main]
fn main() -> ! {
    let config = esp_hal::Config::default();
    let peripherals = esp_hal::init(config);

    // Heap in external PSRAM (8 MB OPI on the ESP32-S3R8).
    esp_alloc::psram_allocator!(peripherals.PSRAM, esp_hal::psram);

    // Task 2 acceptance: the full RGB565 framebuffer (466*466*2 = 434 KB) must fit.
    let pixels = WIDTH as usize * HEIGHT as usize;
    let mut fb: Vec<u16> = Vec::new();
    let fb_ok = fb.try_reserve_exact(pixels).is_ok();
    if fb_ok {
        fb.resize(pixels, 0);
    }

    loop {
        let t = Instant::now().duration_since_epoch().as_millis();
        let mut line = Line::new();
        if fb_ok {
            let _ = write!(line, "FB ok {} B t={}\r\n", fb.len() * 2, t);
        } else {
            let _ = write!(line, "FB FAIL t={}\r\n", t);
        }
        line.emit();
        let start = Instant::now();
        while start.elapsed().as_millis() < 1000 {}
    }
}
