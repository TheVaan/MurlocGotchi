//! Phase 0 hardware spike (work in progress).
//!
//! Done on the board: boot, USB log, PSRAM heap + framebuffer (tasks 1/2), shared I2C bus and
//! AXP2101 (task 3). Task 4 (this file): CO5300 over QSPI + DMA, test image, fps in the log.
//! The remaining steps (touch, audio, SD, ...) are tracked in docs/HANDOVER.md. Driver logic
//! that does not depend on the chip lives in `crates/hw-drivers` (host unit tests).
#![no_std]
#![no_main]

extern crate alloc;

mod display;

use alloc::vec::Vec;
use core::cell::RefCell;
use core::fmt::Write;
use display::{rgb565, Display, PIXELS};
use embedded_hal::i2c::I2c as _;
use embedded_hal_bus::i2c::RefCellDevice;
use esp_backtrace as _;
use esp_hal::{
    delay::Delay,
    gpio::{Level, Output, OutputConfig},
    i2c::master::{Config as I2cConfig, I2c},
    main,
    spi::{
        master::{Config as SpiConfig, Spi},
        Mode,
    },
    time::{Instant, Rate},
};
use murlocgotchi_hw_drivers::axp2101::{self, Axp2101, BatteryCache, ButtonEvent};
use murlocgotchi_hw_drivers::co5300::{HEIGHT, WIDTH};

esp_bootloader_esp_idf::esp_app_desc!();

/// QSPI clock for the panel. 80 MHz (as in the reference firmware) corrupts the picture on
/// this board (bits flipped, wrong colours, GPIO-matrix routing); 40 MHz is clean.
const SPI_MHZ: u32 = 40;

/// Frame period: 33.3 ms = 30 fps = exactly two refresh periods of a 60 Hz panel.
const FRAME_US: u64 = 33_333;
/// Brightness sweep (task 5): period and lowest level (0xFF is full brightness).
const SWEEP_MS: u64 = 6000;
const BRIGHT_MIN: u8 = 0x10;
/// Status log interval; every log line stalls the render loop for a few ms.
const LOG_EVERY_MS: u64 = 10_000;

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

/// Colour bars, grey ramp, edge circle (checks the column offset) and a centre cross.
fn draw_test_image(d: &mut Display) {
    d.fill_rect(0, 0, WIDTH as i32, HEIGHT as i32, rgb565(0, 0, 0));

    // 8 vertical bars: white, yellow, cyan, green, magenta, red, blue, black.
    let bars = [
        (255, 255, 255),
        (255, 255, 0),
        (0, 255, 255),
        (0, 255, 0),
        (255, 0, 255),
        (255, 0, 0),
        (0, 0, 255),
        (40, 40, 40),
    ];
    let bw = WIDTH as i32 / 8;
    for (i, (r, g, b)) in bars.iter().enumerate() {
        d.fill_rect(i as i32 * bw, 100, bw + 1, 160, rgb565(*r, *g, *b));
    }

    // Grey ramp below the bars.
    for x in 0..WIDTH as i32 {
        let v = (x * 255 / (WIDTH as i32 - 1)) as u8;
        d.fill_rect(x, 270, 1, 40, rgb565(v, v, v));
    }

    // Circle on the outer edge: if the offset is wrong it is cut off on one side.
    let c = WIDTH as i32 / 2;
    d.circle_outline(c, c, c - 1, 3, rgb565(255, 255, 255));

    // Centre cross.
    d.fill_rect(c - 15, c - 1, 30, 2, rgb565(255, 0, 0));
    d.fill_rect(c - 1, c - 15, 2, 30, rgb565(255, 0, 0));
}

#[main]
fn main() -> ! {
    let config = esp_hal::Config::default();
    let peripherals = esp_hal::init(config);
    let delay = Delay::new();

    // Heap in external PSRAM (8 MB OPI on the ESP32-S3R8).
    esp_alloc::psram_allocator!(peripherals.PSRAM, esp_hal::psram);

    // Task 2: the full RGB565 framebuffer (466*466*2 = 434 KB) must fit.
    let mut fb: Vec<u16> = Vec::new();
    let fb_ok = fb.try_reserve_exact(PIXELS).is_ok();
    if fb_ok {
        fb.resize(PIXELS, 0);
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

    // Task 4: CO5300 on SPI2 (SCLK 38, CS 12, SIO0-3 = GPIO 4-7), reset on GPIO 39.
    let spi = Spi::new(
        peripherals.SPI2,
        SpiConfig::default()
            .with_frequency(Rate::from_mhz(SPI_MHZ))
            .with_mode(Mode::_0),
    )
    .unwrap()
    .with_sck(peripherals.GPIO38)
    .with_cs(peripherals.GPIO12)
    .with_sio0(peripherals.GPIO4)
    .with_sio1(peripherals.GPIO5)
    .with_sio2(peripherals.GPIO6)
    .with_sio3(peripherals.GPIO7)
    .with_dma(peripherals.DMA_CH0);
    let rst = Output::new(peripherals.GPIO39, Level::High, OutputConfig::default());
    let mut disp = Display::new(spi, rst, fb);
    let init = disp.init(&delay);
    draw_test_image(&mut disp);
    let first_flush = disp.flush();

    let now_us = || Instant::now().duration_since_epoch().as_micros();
    let (mut frames, mut flush_us, mut busy_us) = (0u32, 0u64, 0u64);
    let (mut max_period_us, mut last_start_us, mut overruns) = (0u64, 0u64, 0u32);
    let mut window_start = Instant::now();
    let mut marker_x = 0i32;
    let mut next_deadline_us = now_us() + FRAME_US;

    // Task 5 state: PWR short press = display off/on, long press = brightness sweep on/off.
    let mut disp_on = true;
    let mut sweep = true;
    let mut bright = 0xD0u8; // value set by the init sequence
    let mut flushed = first_flush;

    loop {
        let frame_start_us = now_us();
        if last_start_us != 0 {
            max_period_us = max_period_us.max(frame_start_us - last_start_us);
        }
        last_start_us = frame_start_us;

        // Brightness: triangle wave 0xFF -> BRIGHT_MIN -> 0xFF, or fixed 0xFF when not sweeping.
        let target = if sweep {
            let phase = (frame_start_us / 1000 % SWEEP_MS) as u32;
            let half = (SWEEP_MS / 2) as u32;
            let tri = if phase < half { phase } else { 2 * half - phase };
            (255 - tri * (255 - BRIGHT_MIN as u32) / half) as u8
        } else {
            0xFF
        };
        if target != bright && disp.set_brightness(target).is_ok() {
            bright = target;
        }

        if disp_on {
            // Animated marker below the ramp: every frame differs.
            disp.fill_rect(0, 330, WIDTH as i32, 40, rgb565(0, 0, 0));
            disp.fill_rect(marker_x, 330, 40, 40, rgb565(255, 128, 0));
            marker_x = (marker_x + 7) % (WIDTH as i32 - 40);

            let t0 = Instant::now();
            flushed = disp.flush();
            flush_us += t0.elapsed().as_micros();
        }
        frames += 1;

        match pmu.poll_button() {
            Ok(Some(ButtonEvent::Short)) => {
                short_presses += 1;
                disp_on = !disp_on;
                let r = disp.display_on(disp_on);
                log_line!(
                    delay,
                    "BTN short #{} -> display {} ({:?})",
                    short_presses,
                    if disp_on { "ON" } else { "OFF" },
                    r
                );
            }
            Ok(Some(ButtonEvent::Long)) => {
                long_presses += 1;
                sweep = !sweep;
                log_line!(
                    delay,
                    "BTN long #{} -> sweep {}",
                    long_presses,
                    if sweep { "ON" } else { "OFF" }
                );
            }
            _ => {}
        }

        // Work of this frame (draw + flush + button poll), before pacing.
        busy_us += now_us() - frame_start_us;

        // Fixed frame rate: wait for the deadline; if the frame overran (e.g. a log line
        // blocked on the USB FIFO) resynchronise instead of racing to catch up.
        let n = now_us();
        if n < next_deadline_us {
            while now_us() < next_deadline_us {}
            next_deadline_us += FRAME_US;
        } else {
            overruns += 1;
            next_deadline_us = n + FRAME_US;
        }

        // Logging blocks on the USB FIFO and stalls the animation, so keep it rare.
        let elapsed_ms = window_start.elapsed().as_millis();
        if elapsed_ms >= LOG_EVERY_MS {
            let fps_x10 = frames as u64 * 10_000 / elapsed_ms.max(1);
            let flush_ms_x10 = flush_us / frames.max(1) as u64 / 100;
            let busy_ms_x10 = busy_us / frames.max(1) as u64 / 100;
            let max_period_ms_x10 = max_period_us / 100;
            log_line!(
                delay,
                "DISP fps={}.{} flush={}.{}ms busy={}.{}ms maxgap={}.{}ms overruns={} spi={}MHz on={} sweep={} bright={} init={:?} now={:?}",
                fps_x10 / 10,
                fps_x10 % 10,
                flush_ms_x10 / 10,
                flush_ms_x10 % 10,
                busy_ms_x10 / 10,
                busy_ms_x10 % 10,
                max_period_ms_x10 / 10,
                max_period_ms_x10 % 10,
                overruns,
                SPI_MHZ,
                disp_on,
                sweep,
                bright,
                init,
                flushed
            );
            let t = Instant::now().duration_since_epoch().as_millis();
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
                "PMU id={:?} (want {}) rail={} irq={} fb={} t={}",
                chip_id,
                axp2101::EXPECTED_CHIP_ID,
                rail_ok,
                irq_ok,
                fb_ok,
                t
            );
            let pct = battery.get(t, || pmu.battery_percent()).ok();
            log_line!(
                delay,
                "PMU bat={:?}% usb={:?} chg={:?} short={} long={}",
                pct,
                pmu.usb_present().ok(),
                pmu.is_charging().ok(),
                short_presses,
                long_presses
            );
            frames = 0;
            flush_us = 0;
            busy_us = 0;
            max_period_us = 0;
            overruns = 0;
            window_start = Instant::now();
            // The log above took a while; do not count it as an overrun of the next frame.
            next_deadline_us = now_us() + FRAME_US;
            last_start_us = 0;
        }
    }
}
