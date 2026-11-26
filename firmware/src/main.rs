//! Phase 0 hardware spike (work in progress).
//!
//! Done on the board: boot, USB log, PSRAM heap + 434 KB framebuffer (tasks 1/2).
//! Task 3 (this file): shared I2C bus, bus scan, AXP2101 (display rail, battery, charge,
//! USB, PWR button). The remaining steps (QSPI display, touch, audio, SD, ...) are tracked
//! in docs/HANDOVER.md. Driver logic that does not depend on the chip lives in
//! `crates/hw-drivers` and is covered by host unit tests.
#![no_std]
#![no_main]

extern crate alloc;

use alloc::vec::Vec;
use core::cell::RefCell;
use core::fmt::Write;
use embedded_hal::i2c::I2c as _;
use embedded_hal_bus::i2c::RefCellDevice;
use esp_backtrace as _;
use esp_hal::{
    delay::Delay,
    i2c::master::{Config as I2cConfig, I2c},
    main,
    time::{Instant, Rate},
};
use murlocgotchi_hw_drivers::axp2101::{self, Axp2101, BatteryCache, ButtonEvent};
use murlocgotchi_hw_drivers::co5300::{HEIGHT, WIDTH};

esp_bootloader_esp_idf::esp_app_desc!();

/// Fixed-size line buffer so a status line goes out in a single write.
///
/// Over USB/IP the USB-Serial-JTAG FIFO is drained slowly and fragmented
/// `println!` output loses bytes; one `write_str` per line survives.
struct Line {
    buf: [u8; 128],
    len: usize,
}

impl Line {
    fn new() -> Self {
        Self { buf: [0; 128], len: 0 }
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

/// Format one line, send it in one write and leave the FIFO time to drain.
macro_rules! log_line {
    ($delay:expr, $($arg:tt)*) => {{
        let mut line = Line::new();
        let _ = write!(line, $($arg)*);
        let _ = line.write_str("\r\n");
        line.emit();
        $delay.delay_millis(20);
    }};
}

#[main]
fn main() -> ! {
    let config = esp_hal::Config::default();
    let peripherals = esp_hal::init(config);
    let delay = Delay::new();

    // Heap in external PSRAM (8 MB OPI on the ESP32-S3R8).
    esp_alloc::psram_allocator!(peripherals.PSRAM, esp_hal::psram);

    // Task 2 acceptance: the full RGB565 framebuffer (466*466*2 = 434 KB) must fit.
    let pixels = WIDTH as usize * HEIGHT as usize;
    let mut fb: Vec<u16> = Vec::new();
    let fb_ok = fb.try_reserve_exact(pixels).is_ok();
    if fb_ok {
        fb.resize(pixels, 0);
    }

    // Task 3: one I2C bus (SDA 15, SCL 14) shared by PMU, RTC, touch, codec, IMU, IO expander.
    let i2c = I2c::new(
        peripherals.I2C0,
        I2cConfig::default().with_frequency(Rate::from_khz(400)),
    )
    .unwrap()
    .with_sda(peripherals.GPIO15)
    .with_scl(peripherals.GPIO14);
    let bus = RefCell::new(i2c);

    // Bus scan: which addresses ack? (verifies the [ungeprueft] addresses in HARDWARE.md)
    let mut found = [0u8; 16];
    let mut n_found = 0;
    {
        let mut dev = RefCellDevice::new(&bus);
        for addr in 0x08u8..0x78 {
            if dev.write(addr, &[]).is_ok() && n_found < found.len() {
                found[n_found] = addr;
                n_found += 1;
            }
        }
    }

    let mut pmu = Axp2101::new(RefCellDevice::new(&bus));
    let chip_id = pmu.chip_id().ok();
    // The OLED VDD hangs on BLDO1: 3.3 V before any display init.
    let rail_ok = pmu.enable_display_rail(3300).is_ok();
    let irq_ok = pmu.enable_button_irq().is_ok();

    let mut battery = BatteryCache::new();
    let (mut short_presses, mut long_presses) = (0u32, 0u32);

    loop {
        let t = Instant::now().duration_since_epoch().as_millis();

        // Wait one second, polling the PWR button every 50 ms.
        let start = Instant::now();
        while start.elapsed().as_millis() < 1000 {
            match pmu.poll_button() {
                Ok(Some(ButtonEvent::Short)) => {
                    short_presses += 1;
                    log_line!(delay, "BTN short #{}", short_presses);
                }
                Ok(Some(ButtonEvent::Long)) => {
                    long_presses += 1;
                    log_line!(delay, "BTN long #{}", long_presses);
                }
                _ => {}
            }
            delay.delay_millis(50);
        }

        if fb_ok {
            log_line!(delay, "FB ok {} B t={}", fb.len() * 2, t);
        } else {
            log_line!(delay, "FB FAIL t={}", t);
        }

        let mut scan = Line::new();
        let _ = write!(scan, "I2C found:");
        for a in &found[..n_found] {
            let _ = write!(scan, " {:02X}", a);
        }
        let _ = scan.write_str("\r\n");
        scan.emit();
        delay.delay_millis(20);

        log_line!(
            delay,
            "PMU id={:?} (want {}) rail={} irq={}",
            chip_id,
            axp2101::EXPECTED_CHIP_ID,
            rail_ok,
            irq_ok
        );

        let pct = battery.get(t, || pmu.battery_percent()).ok();
        log_line!(
            delay,
            "PMU bat={:?}% present={:?} usb={:?} chg={:?} short={} long={}",
            pct,
            pmu.battery_present().ok(),
            pmu.usb_present().ok(),
            pmu.is_charging().ok(),
            short_presses,
            long_presses
        );
    }
}
