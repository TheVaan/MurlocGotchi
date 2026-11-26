//! Phase 0 hardware spike (work in progress, NOT yet built or run on the board).
//!
//! Step 1/2 only: boot, USB log, PSRAM heap and the 434 KB framebuffer allocation.
//! The remaining steps (PMU, QSPI display, touch, audio, SD, ...) are tracked in
//! docs/HANDOVER.md. Driver logic that does not depend on the chip lives in
//! `crates/hw-drivers` and is covered by host unit tests.
#![no_std]
#![no_main]

extern crate alloc;

use alloc::vec::Vec;
use esp_backtrace as _;
use esp_hal::{main, time::Instant};
use murlocgotchi_hw_drivers::co5300::{HEIGHT, WIDTH};

esp_bootloader_esp_idf::esp_app_desc!();

#[main]
fn main() -> ! {
    let config = esp_hal::Config::default();
    let peripherals = esp_hal::init(config);

    // Heap in external PSRAM (8 MB OPI on the ESP32-S3R8).
    esp_alloc::psram_allocator!(peripherals.PSRAM, esp_hal::psram);

    esp_println::logger::init_logger_from_env();
    log::info!("MurlocGotchi phase 0 spike");

    // Task 2 acceptance: the full RGB565 framebuffer (466*466*2 = 434 KB) must fit.
    let mut fb: Vec<u16> = Vec::new();
    match fb.try_reserve_exact(WIDTH as usize * HEIGHT as usize) {
        Ok(()) => {
            fb.resize(WIDTH as usize * HEIGHT as usize, 0);
            log::info!("framebuffer allocated: {} bytes in PSRAM", fb.len() * 2);
        }
        Err(_) => log::error!("framebuffer allocation FAILED"),
    }

    loop {
        let t = Instant::now().duration_since_epoch().as_millis();
        log::info!("alive t={} ms", t);
        let start = Instant::now();
        while start.elapsed().as_millis() < 1000 {}
    }
}
