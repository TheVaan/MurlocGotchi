//! Phase 0 hardware spike (work in progress).
//!
//! Done on the board: boot, USB log, PSRAM heap + framebuffer (tasks 1/2), shared I2C bus and
//! AXP2101 (task 3). Task 4 (this file): CO5300 over QSPI + DMA, test image, fps in the log.
//! The remaining steps (touch, audio, SD, ...) are tracked in docs/HANDOVER.md. Driver logic
//! that does not depend on the chip lives in `crates/hw-drivers` (host unit tests).
#![no_std]
#![no_main]

extern crate alloc;

mod anim;
mod audio;
mod clock;
mod display;
mod format_card;
mod game;
mod sd;
mod scene;
mod sleep;
mod sounds;
mod store;
mod touch;
mod usb_transfer;

use alloc::vec::Vec;
use core::cell::RefCell;
use core::fmt::Write;
use anim::AnimTest;
use audio::Audio;
use display::{rgb565, Display, Rect, PIXELS};
use embedded_hal::i2c::I2c as _;
use embedded_sdmmc::Timestamp;
use scene::Scene;
use touch::TouchTest;
use embedded_hal_bus::i2c::RefCellDevice;
use esp_backtrace as _;
use esp_hal::{
    clock::CpuClock,
    delay::Delay,
    gpio::{Input, InputConfig, Io, Level, Output, OutputConfig, Pull},
    i2c::master::{Config as I2cConfig, I2c, SoftwareTimeout},
    main,
    spi::{
        master::{Config as SpiConfig, Spi},
        Mode,
    },
    time::{Duration, Instant, Rate},
};
use murlocgotchi_hw_drivers::axp2101::{self, Axp2101, BatteryCache, ButtonEvent};
use murlocgotchi_hw_drivers::cst9217::{self, Cst9217};
use murlocgotchi_hw_drivers::es8311::Es8311;
use murlocgotchi_hw_drivers::gesture::Gesture;
use murlocgotchi_hw_drivers::pcf85063::{DateTime, Pcf85063};
use murlocgotchi_hw_drivers::power_button::{PowerButton, PowerEvent};
use murlocgotchi_hw_drivers::qmi8658::{self, Qmi8658};
use murlocgotchi_hw_drivers::tca9554::{self, Tca9554};
use murlocgotchi_hw_drivers::shake::{magnitude_mg, ShakeDetector};

esp_bootloader_esp_idf::esp_app_desc!();

/// QSPI clock for the panel. 80 MHz (as in the reference firmware) corrupts the picture on
/// this board (bits flipped, wrong colours, GPIO-matrix routing); 40 MHz is clean.
const SPI_MHZ: u32 = 40;

/// Steady ticks during the animation demo, used to hear audio problems (task 10b). Off: they
/// are annoying in normal use.
const AMBIENT_TICKS: bool = false;

/// Sleep (task 12): the chip naps this long (ms) at a time, then looks at the PWR button, which
/// cannot wake it on its own (it is only visible over I2C). A touch wakes it at once. Shorter =
/// quicker response to the button, but more current.
const SLEEP_POLL_MS: u64 = 100;

/// Run the microSD self test once at boot (task 10).
const SD_TEST: bool = false;

/// Switch the whole audio path off (debugging: does it disturb anything else?).
const AUDIO_ENABLED: bool = true;

/// What the firmware shows: task 6 sprite scene, task 7 touch paint canvas, task 8 clock or
/// task 10b animation played from the SD card.
#[derive(Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)] // the demo in use is picked by the DEMO constant
enum Demo {
    Sprite,
    Touch,
    Clock,
    Anim,
    /// Task 12: the clock with the PWR button as the power control: short press = sleep, hold
    /// 3 s = off, a press wakes or switches on.
    Sleep,
    /// The game itself: `murlocgotchi_core` and `murlocgotchi_ui` on the board (`game.rs`).
    Game,
}
const DEMO: Demo = Demo::Game;
/// The demos that show the RTC clock.
const SHOW_CLOCK: bool = matches!(DEMO, Demo::Clock | Demo::Sleep);

/// Unix time of the flash (set by `MG_BUILD_UNIX`, see `build.rs`): start time for an RTC
/// that has lost its time.
const BUILD_UNIX: u64 = parse_u64(env!("MG_BUILD_UNIX"));
/// The clock demo shows local time: UTC + 1 h (CET). The RTC itself always holds UTC.
const DISPLAY_OFFSET_S: i64 = 3600;

const fn parse_u64(s: &str) -> u64 {
    let b = s.as_bytes();
    let mut i = 0;
    let mut v = 0u64;
    while i < b.len() {
        v = v * 10 + (b[i] - b'0') as u64;
        i += 1;
    }
    v
}

/// Send the whole frame every time instead of the dirty rectangle (for comparing the two).
const FULL_FLUSH: bool = false;

/// Frame period. 33.3 ms = 30 fps = exactly two refresh periods of a 60 Hz panel.
const FRAME_US: u64 = match DEMO {
    // The creature animations of the render test run at 12 fps.
    Demo::Anim => 83_333,
    _ => 33_333,
};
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
    buf: [u8; 520],
    len: usize,
}

impl Line {
    fn new() -> Self {
        Self { buf: [0; 520], len: 0 }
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

/// `YYYY-MM-DD HH:MM:SS` for the log, `none` when there is no valid time.
struct DtStr(Option<DateTime>);

impl core::fmt::Display for DtStr {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match &self.0 {
            Some(d) => write!(
                f,
                "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
                d.year, d.month, d.day, d.hour, d.minute, d.second
            ),
            None => f.write_str("none"),
        }
    }
}

/// Counts of the gestures seen so far (shown in the status line).
#[derive(Default)]
struct GestureLog {
    tap: u32,
    left: u32,
    right: u32,
    up: u32,
    down: u32,
    last: Option<Gesture>,
}

impl GestureLog {
    fn record(&mut self, g: Gesture) {
        match g {
            Gesture::Tap(_) => self.tap += 1,
            Gesture::SwipeLeft => self.left += 1,
            Gesture::SwipeRight => self.right += 1,
            Gesture::SwipeUp => self.up += 1,
            Gesture::SwipeDown => self.down += 1,
        }
        self.last = Some(g);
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
    // The pixel work (blend, copy) is CPU bound: run at the maximum clock (240 MHz on the S3).
    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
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
        // A stuck chip must not freeze the firmware: fail a transaction after 50 ms.
        I2cConfig::default()
            .with_frequency(Rate::from_khz(400))
            .with_software_timeout(SoftwareTimeout::Transaction(Duration::from_millis(50))),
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

    // Task 7: CST9217 touch (I2C 0x5A, INT = GPIO 11 active low, RST = GPIO 40).
    let mut io = Io::new(peripherals.IO_MUX);
    touch::install(
        &mut io,
        Input::new(peripherals.GPIO11, InputConfig::default().with_pull(Pull::Up)),
    );
    let mut tp_rst = Output::new(peripherals.GPIO40, Level::High, OutputConfig::default());
    tp_rst.set_low();
    delay.delay_millis(10);
    tp_rst.set_high();
    delay.delay_millis(100);
    let mut touch_dev = Cst9217::new(RefCellDevice::new(&bus));
    let (mut seen_edges, mut touch_reads, mut touch_errors) = (0u32, 0u32, 0u32);
    // Raw reports kept for the status line (a log line printed during a touch can be lost).
    let (mut last_raw, mut first_press_raw, mut got_first_press) = ([0u8; 10], [0u8; 10], false);
    let mut gestures = GestureLog::default();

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
    let mut scene = matches!(DEMO, Demo::Sprite | Demo::Anim).then(|| Scene::new(&mut disp));
    let mut touch_test = match DEMO {
        Demo::Touch => Some(TouchTest::new(&mut disp)),
        Demo::Clock | Demo::Anim | Demo::Sleep => Some(TouchTest::gestures_only()),
        Demo::Sprite | Demo::Game => None,
    };
    let first_flush = disp.flush();

    // Task 8: PCF85063 RTC. It keeps UTC; a time that is missing or implausible (oscillator
    // stopped, factory value) is replaced by the build/flash time, a valid one is kept.
    let mut rtc = Pcf85063::new(RefCellDevice::new(&bus));
    let build_time = DateTime::from_unix(BUILD_UNIX);
    let boot_time = rtc.read().ok().flatten().filter(|d| d.is_plausible() && d.year >= 2025);
    let boot_action = if boot_time.is_some() {
        "kept"
    } else if rtc.set(&build_time).is_ok() {
        "set_to_build"
    } else {
        "set_FAILED"
    };
    let (mut rtc_now, mut rtc_last_us, mut rtc_sets, mut rtc_errors) = (boot_time, 0u64, 0u32, 0u32);
    let mut pending_gesture: Option<Gesture> = None;

    // Task 12: the chip's own RTC/sleep controller, and what a deep sleep left behind. After a
    // deep sleep the chip reboots; the sleep count and start time survive in RTC memory.
    let mut lpwr = esp_hal::rtc_cntl::Rtc::new(peripherals.LPWR);
    let woke_deep = esp_hal::rtc_cntl::reset_reason(esp_hal::system::Cpu::ProCpu)
        == Some(esp_hal::rtc_cntl::SocResetReason::CoreDeepSleep);
    let deep_wake: Option<(u32, u64, alloc::string::String)> = if woke_deep {
        sleep::deep_sleep_record().map(|(n, start)| {
            let now_unix = rtc_now.map_or(0, |d| d.to_unix());
            (n, now_unix.saturating_sub(start), alloc::format!("{:?}", esp_hal::rtc_cntl::wakeup_cause()))
        })
    } else {
        None
    };
    // The PWR button, read from the I/O expander (it reaches no ESP32 pin). The press that
    // switched the board on or woke it must not count, so start by ignoring a press in progress.
    let mut expander = Tca9554::new(RefCellDevice::new(&bus));
    let mut pwr = PowerButton::new();
    pwr.ignore_until_release();
    let (mut pwr_last_us, mut pending_pwr): (u64, Option<PowerEvent>) = (0, None);
    let (mut light_sleeps, mut last_light_ms, mut last_light_rtc_s, mut psram_ok) = (0u32, 0u64, -1i64, true);
    let mut last_light = alloc::string::String::from("-");
    let mut psram_probe = alloc::vec![0u32; 4096];

    // Task 9: ES8311 playback. I2S has to run first (the codec takes its clock from BCLK), then
    // the codec is initialised over I2C; a jingle confirms that sound works.
    let audio_start = if AUDIO_ENABLED {
        Audio::start(
            peripherals.I2S0,
            peripherals.DMA_CH1,
            peripherals.GPIO42,
            peripherals.GPIO9,
            peripherals.GPIO45,
            peripherals.GPIO8,
            peripherals.GPIO46,
        )
    } else {
        Err("disabled")
    };
    let audio_err = audio_start.as_ref().err().copied();
    let mut audio = audio_start.ok();
    let mut codec = Es8311::new(RefCellDevice::new(&bus));
    let codec_probe = codec.probe();
    let codec_init = if codec_probe { codec.init().is_ok() } else { false };
    // (the game plays its own start melody once its settings are loaded: it must obey "sound off")
    if let (Some(a), true, true) = (audio.as_mut(), codec_init, DEMO != Demo::Game) {
        a.play(audio::JINGLE, Instant::now().duration_since_epoch().as_micros());
    }

    // Task 11: QMI8658 accelerometer (I2C 0x6B), polled in the idle time of the main loop.
    let mut imu = Qmi8658::new(RefCellDevice::new(&bus));
    let imu_init = imu.init(&mut Delay::new());
    let imu_ok = imu_init.is_ok();
    let imu_state = alloc::format!("{:?}", imu_init);
    let mut shake = ShakeDetector::new();
    let (mut imu_last_us, mut imu_samples, mut imu_errors, mut shakes) = (0u64, 0u32, 0u32, 0u32);
    let mut imu_mg = [0i32; 3];
    let mut shake_pending = false;
    let mut banner_until_us = 0u64;

    // microSD: the task 10 self test (blocks for a few seconds, once) or, for the animation demo
    // (task 10b), open the card and the test animation. File time stamps use the local time
    // shown by the clock.
    let local = rtc_now.unwrap_or(build_time).shifted(DISPLAY_OFFSET_S);
    let stamp = Timestamp::from_calendar(local.year, local.month, local.day, local.hour, local.minute, local.second)
        .unwrap_or(Timestamp::from_calendar(2026, 1, 1, 0, 0, 0).unwrap());
    let mut game_sd: Option<sd::SdFiles> = None;
    let mut game_unformatted: Option<sd::UnformattedCard> = None;
    let (sd_lines, anim_src) = match DEMO {
        // the game reads its asset files from the card
        Demo::Game => {
            let (start, lines) = sd::open_assets(
                peripherals.SPI3,
                peripherals.GPIO2,
                peripherals.GPIO1,
                peripherals.GPIO3,
                peripherals.GPIO41,
                stamp,
            );
            match start {
                sd::CardStart::Ready(files) => game_sd = Some(files),
                sd::CardStart::Unformatted(card) => game_unformatted = Some(card),
                sd::CardStart::Missing => {}
            }
            (lines, None)
        }
        Demo::Anim => match sd::open_anim(
            peripherals.SPI3,
            peripherals.GPIO2,
            peripherals.GPIO1,
            peripherals.GPIO3,
            peripherals.GPIO41,
            stamp,
        ) {
            Ok((src, lines)) => (lines, Some(src)),
            Err(lines) => (lines, None),
        },
        _ if SD_TEST => (
            sd::selftest(
                peripherals.SPI3,
                peripherals.GPIO2,
                peripherals.GPIO1,
                peripherals.GPIO3,
                peripherals.GPIO41,
                stamp,
            ),
            None,
        ),
        _ => (Vec::new(), None),
    };
    let mut sd_lines = sd_lines;
    if let Some(a) = audio.as_ref() {
        sd_lines.push(alloc::format!("audio dma buffer @{:#x}, descriptors @{:#x}", a.buf_addr, a.desc_addr));
    }
    let mut anim = anim_src.map(AnimTest::new);

    let now_us = || Instant::now().duration_since_epoch().as_micros();
    let (mut frames, mut flush_us, mut draw_us, mut busy_us) = (0u32, 0u64, 0u64, 0u64);
    let (mut max_period_us, mut last_start_us, mut overruns) = (0u64, 0u64, 0u32);
    let mut window_start = Instant::now();
    let mut next_deadline_us = now_us() + FRAME_US;

    // Task 5 state: PWR short press = display off/on, long press = brightness sweep on/off.
    let mut disp_on = true;
    let mut sweep = false; // off for the sprite test: full brightness
    let mut bright = 0xD0u8; // value set by the init sequence
    let mut flushed = first_flush;

    // Touch service: read the report only after INT fired, feed the paint test, log the first
    // raw reports and every gesture. Runs once per frame and in the idle time before the
    // frame deadline.
    macro_rules! service_touch {
        () => {{
            if touch::pending(&mut seen_edges) {
                match touch_dev.read_raw() {
                    Ok(raw) => {
                        touch_reads += 1;
                        last_raw = raw;
                        let p = cst9217::parse(&raw);
                        if p.is_some() && !got_first_press {
                            got_first_press = true;
                            first_press_raw = raw;
                        }
                        if let Some(t) = touch_test.as_mut() {
                            if let Some(g) = t.handle(&mut disp, p, now_us()) {
                                gestures.record(g);
                                pending_gesture = Some(g);
                            }
                        }
                    }
                    Err(_) => touch_errors += 1,
                }
            }
            if let Some(t) = touch_test.as_mut() {
                if let Some(g) = t.tick(&mut disp, now_us()) {
                    gestures.record(g);
                    pending_gesture = Some(g);
                }
            }
        }};
    }

    // Keeps the I2S DMA buffer topped up (call often) and switches the amplifier off when idle.
    macro_rules! service_audio {
        () => {{
            if let Some(a) = audio.as_mut() {
                a.service(now_us());
            }
        }};
    }

    // IMU service: read a new accelerometer sample about every 8 ms (125 Hz) and feed the shake
    // detector. Runs once per frame and in the idle time before the frame deadline.
    // PWR button service: sample the expander every 10 ms (sleep demo only; the other demos use
    // the PMU's own short/long interrupts further down).
    macro_rules! service_pwr {
        () => {{
            if DEMO == Demo::Sleep && now_us().saturating_sub(pwr_last_us) >= 10_000 {
                pwr_last_us = now_us();
                if let Ok(input) = expander.read_input() {
                    if let Some(ev) = pwr.update((now_us() / 1000) as u32, tca9554::pwr_pressed(input)) {
                        pending_pwr = Some(ev);
                    }
                }
            }
        }};
    }

    macro_rules! service_imu {
        () => {{
            if imu_ok && now_us().saturating_sub(imu_last_us) >= 8_000 {
                imu_last_us = now_us();
                match imu.read_accel() {
                    Ok(Some(raw)) => {
                        imu_mg = qmi8658::accel_to_mg(raw);
                        imu_samples += 1;
                        if shake.update((now_us() / 1000) as u32, imu_mg) {
                            shakes += 1;
                            shake_pending = true;
                        }
                    }
                    Ok(None) => {}
                    Err(_) => imu_errors += 1,
                }
            }
        }};
    }

    // A coloured bar at the top of the display for `ms` milliseconds (feedback without text).
    macro_rules! show_banner {
        ($color:expr, $ms:expr) => {{
            disp.fill_rect(133, 40, 200, 24, $color);
            let _ = disp.flush_rect(Rect::new(133, 40, 200, 24));
            banner_until_us = now_us() + $ms * 1000;
        }};
    }
    // The result of a sleep on the display, since the USB log does not survive it: a coloured
    // bar (green = touch, yellow = timer, blue = other) with three numbers below: seconds slept
    // (3 digits), wake cause code (1 = touch/GPIO, 2 = timer, 3 = ext0, 0 = unknown, 9 = other)
    // and how many sleeps so far (2 digits). Shown for 6 s.
    // `$max_secs` is the timer of that sleep: esp-hal reports "unknown" (code 0) as the cause of a
    // light sleep, so then a sleep clearly shorter than the timer counts as a touch (green).
    // `$psram` is Some(true/false) after a light sleep: a square, green = PSRAM content intact.
    macro_rules! show_wake {
        ($cause:expr, $secs:expr, $count:expr, $psram:expr) => {{
            let code = sleep::cause_code($cause);
            let color = match code {
                1 | 3 | 6 => rgb565(60, 220, 60),
                2 => rgb565(255, 200, 0),
                _ => rgb565(60, 120, 255),
            };
            disp.fill_rect(133, 40, 200, 54, rgb565(0, 0, 0));
            disp.fill_rect(133, 40, 200, 24, color);
            clock::draw_number(&mut disp, 133, 68, ($secs).min(999) as u32, 3, rgb565(255, 255, 255));
            clock::draw_number(&mut disp, 203, 68, code, 1, rgb565(90, 200, 255));
            clock::draw_number(&mut disp, 243, 68, ($count).min(99) as u32, 2, rgb565(160, 160, 160));
            let sq = match $psram {
                Some(true) => rgb565(60, 220, 60),
                Some(false) => rgb565(255, 40, 40),
                None => rgb565(60, 60, 60),
            };
            disp.fill_rect(303, 68, 24, 24, sq);
            let _ = disp.flush_rect(Rect::new(133, 40, 200, 54));
            banner_until_us = now_us() + 6_000_000;
        }};
    }
    if let Some((n, slept_s, cause)) = &deep_wake {
        show_wake!(cause.as_str(), *slept_s, *n, None::<bool>);
    }

    // Status log line that keeps the audio buffer topped up: a plain log line waits 20 ms for the
    // USB FIFO, a block of them lets the 64 ms DMA buffer run dry (heard as stutter).
    macro_rules! slog {
        ($delay:expr, $($arg:tt)*) => {{
            log_line!($delay, $($arg)*);
            service_audio!();
        }};
    }
    let mut first_status = true;

    if DEMO == Demo::Game {
        game::run(game::Board {
            disp,
            touch: touch_dev,
            rtc,
            pmu,
            expander,
            audio,
            audio_ok: codec_init,
            boot_unix: rtc_now.map_or(BUILD_UNIX, |d| d.to_unix()),
            seen_edges,
            flash: peripherals.FLASH,
            lpwr,
            sd: game_sd,
            unformatted: game_unformatted,
            usb: usb_transfer::UsbLink::new(peripherals.USB_DEVICE),
            sd_note: sd_lines.join("; "),
        });
    }

    loop {
        let frame_start_us = now_us();
        service_audio!();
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
            if let (Demo::Anim, Some(a), Some(scene)) = (DEMO, anim.as_mut(), scene.as_mut()) {
                // Task 10b: fetch the frame from the card (or from RAM), draw, flush. The audio
                // refill runs between the pieces of a long read.
                a.step(&mut disp, scene, now_us(), &mut || service_audio!());
            } else if let (Demo::Sprite, Some(scene)) = (DEMO, scene.as_mut()) {
                // Task 6: move the sprite, then send only the rectangle that changed.
                let t0 = Instant::now();
                let dirty = scene.step(&mut disp);
                draw_us += t0.elapsed().as_micros();

                let t1 = Instant::now();
                flushed = if FULL_FLUSH { disp.flush() } else { disp.flush_rect(dirty) };
                flush_us += t1.elapsed().as_micros();
            }
        }
        if DEMO == Demo::Anim && AMBIENT_TICKS {
            // Steady ticks so a late audio refill is audible; restart them when they end.
            if let Some(a) = audio.as_mut() {
                if codec_init && !a.is_busy() {
                    a.play(audio::AMBIENT, now_us());
                }
            }
        }
        frames += 1;

        // Task 11: a shake plays a chirp and shows a yellow bar at the top for 0.6 s.
        if shake_pending {
            shake_pending = false;
            if codec_init {
                if let Some(a) = audio.as_mut() {
                    a.play(audio::SHAKE, now_us());
                }
            }
            if disp_on && SHOW_CLOCK {
                show_banner!(rgb565(255, 200, 0), 600);
            }
        }
        if banner_until_us != 0 && now_us() >= banner_until_us {
            banner_until_us = 0;
            disp.fill_rect(133, 40, 200, 54, rgb565(0, 0, 0));
            let _ = disp.flush_rect(Rect::new(133, 40, 200, 54));
        }

        // Task 8: swipes set the RTC (left/right -/+ 1 minute, down/up -/+ 1 hour).
        if let Some(g) = pending_gesture.take() {
            let delta = match g {
                Gesture::SwipeRight => 60,
                Gesture::SwipeLeft => -60,
                Gesture::SwipeUp => 3600,
                Gesture::SwipeDown => -3600,
                Gesture::Tap(_) => 0,
            };
            // Task 9: a beep for every tap, a two-tone chirp for every swipe.
            if codec_init {
                if let Some(a) = audio.as_mut() {
                    let sound = if matches!(g, Gesture::Tap(_)) { audio::TAP } else { audio::SWIPE };
                    a.play(sound, now_us());
                }
            }
            // Task 10b: a tap switches between streaming from the card and playing from RAM.
            if DEMO == Demo::Anim && matches!(g, Gesture::Tap(_)) {
                if let Some(a) = anim.as_mut() {
                    a.toggle(&mut || service_audio!());
                }
            }
            if DEMO == Demo::Clock && delta != 0 {
                if let Some(dt) = rtc_now {
                    if rtc.set(&dt.shifted(delta)).is_ok() {
                        rtc_sets += 1;
                        rtc_last_us = 0; // read back and redraw right away
                    }
                }
            }
        }

        // PWR button (task 12): hold 3 s = off, short press = sleep.
        if let Some(ev) = pending_pwr.take() {
            match ev {
                PowerEvent::Long => {
                    // Off: the PMU switches every rail off; a press of PWR switches it on again,
                    // in hardware. The RTC chip keeps running.
                    if let Some(a) = audio.as_mut() {
                        a.shutdown_pa();
                    }
                    let _ = disp.display_on(false);
                    delay.delay_millis(100);
                    let _ = pmu.shutdown();
                    delay.delay_millis(1500);
                    // Still running: the PMU did not switch off (USB power present?). Say so.
                    let _ = disp.display_on(true);
                    pwr.ignore_until_release();
                    disp.fill_rect(133, 40, 200, 24, rgb565(255, 40, 40));
                    let _ = disp.flush_rect(Rect::new(133, 40, 200, 24));
                    banner_until_us = now_us() + 4_000_000;
                }
                PowerEvent::Short => {
                    let before_unix = rtc.read().ok().flatten().map(|d| d.to_unix());
                    if let Some(a) = audio.as_mut() {
                        a.shutdown_pa();
                    }
                    let _ = disp.display_on(false);
                    let _ = disp.write_cmd(0x10, &[]); // sleep in
                    let _ = pmu.disable_display_rail();
                    touch::wait_idle(&delay);
                    // A pattern in PSRAM, to see after waking that it survived.
                    let pat = |i: usize| (i as u32).wrapping_mul(2_654_435_761) ^ 0xA5A5_5A5A;
                    for (i, w) in psram_probe.iter_mut().enumerate() {
                        *w = pat(i);
                    }
                    // Sleep in short naps; after each one look at the PWR button (only readable
                    // over I2C, it cannot wake the chip) and at the touch controller. A touch
                    // wakes the nap early through the INT line, but the pulse can be over by the
                    // time we look, so the controller is asked whether a finger is down.
                    // `why` (6 = PWR button, 7 = touch) and the nap count are shown on the
                    // display after waking, because the USB log is gone in light sleep.
                    let mut naps = 0u32;
                    let why = loop {
                        sleep::light_sleep(&mut lpwr, SLEEP_POLL_MS);
                        naps += 1;
                        if expander.read_input().is_ok_and(tca9554::pwr_pressed) {
                            break 6u32;
                        }
                        if touch::int_low()
                            || touch_dev.read_raw().is_ok_and(|r| cst9217::parse(&r).is_some())
                        {
                            break 7;
                        }
                    };
                    // Awake: display rail, panel reset and init, the whole picture again.
                    let _ = pmu.enable_display_rail(3300);
                    delay.delay_millis(20);
                    let _ = disp.init(&delay);
                    bright = 0xD0;
                    let _ = disp.flush();
                    // The press that woke us (and its release) must not count again.
                    pwr.ignore_until_release();
                    psram_ok = psram_probe.iter().enumerate().all(|(i, w)| *w == pat(i));
                    light_sleeps += 1;
                    last_light = alloc::string::String::from(match why {
                        6 => "Pwr",
                        7 => "Int",
                        _ => "Gpio",
                    });
                    let after_unix = rtc.read().ok().flatten().map(|d| d.to_unix());
                    last_light_rtc_s = match (before_unix, after_unix) {
                        (Some(b), Some(a)) => a.saturating_sub(b) as i64,
                        _ => -1,
                    };
                    last_light_ms = last_light_rtc_s.max(0) as u64 * 1000;
                    rtc_last_us = 0; // redraw the clock right away
                    // Numbers: 000 (unused), why it ended (6 PWR / 7 touch), number of naps
                    // (2 digits), square = PSRAM intact.
                    show_wake!(last_light.as_str(), 0u64, naps, Some(psram_ok));
                    next_deadline_us = now_us() + FRAME_US;
                    last_start_us = 0;
                }
            }
        }

        // Task 8: read the RTC once per second; in the clock demo draw it (local time =
        // UTC + DISPLAY_OFFSET_S) and send only the clock area.
        if now_us().saturating_sub(rtc_last_us) >= 1_000_000 {
            rtc_last_us = now_us();
            rtc_now = match rtc.read() {
                Ok(Some(dt)) if dt.is_plausible() => Some(dt),
                _ => {
                    rtc_errors += 1;
                    None
                }
            };
            if SHOW_CLOCK && disp_on {
                let shown = rtc_now.unwrap_or(build_time).shifted(DISPLAY_OFFSET_S);
                let t0 = Instant::now();
                let area = clock::draw(&mut disp, &shown, rtc_now.is_some());
                draw_us += t0.elapsed().as_micros();
                let t1 = Instant::now();
                flushed = disp.flush_rect(area);
                flush_us += t1.elapsed().as_micros();
            }
        }

        // In the sleep demo the PWR button is handled above (via the expander); the PMU's own
        // short/long interrupts are still read so they get cleared, but not acted on.
        let button = if DEMO == Demo::Sleep {
            pmu.poll_button().map(|_| None)
        } else {
            pmu.poll_button()
        };
        match button {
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
            Ok(Some(ButtonEvent::Long)) if SHOW_CLOCK => {
                // Back to a known time: flash moment + time since boot.
                long_presses += 1;
                let uptime_s = (now_us() / 1_000_000) as i64;
                let r = rtc.set(&build_time.shifted(uptime_s));
                if r.is_ok() {
                    rtc_sets += 1;
                    rtc_last_us = 0;
                }
                log_line!(delay, "BTN long #{} -> RTC set to build time ({:?})", long_presses, r.is_ok());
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
        service_touch!();
        service_audio!();
        service_imu!();
        service_pwr!();
        let n = now_us();
        if n < next_deadline_us {
            while now_us() < next_deadline_us {
                service_touch!();
                service_audio!();
                service_imu!();
                service_pwr!();
            }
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
            let draw_ms_x10 = draw_us / frames.max(1) as u64 / 100;
            let (restore_us, blit_us) = scene.as_ref().map_or((0, 0), |s| (s.restore_us, s.blit_us));
            let restore_x10 = restore_us / frames.max(1) as u64 / 100;
            let blit_x10 = blit_us / frames.max(1) as u64 / 100;
            if let Some(s) = scene.as_mut() {
                s.restore_us = 0;
                s.blit_us = 0;
            }
            let busy_ms_x10 = busy_us / frames.max(1) as u64 / 100;
            let max_period_ms_x10 = max_period_us / 100;
            slog!(
                delay,
                "DISP fps={}.{} draw={}.{}ms (restore={}.{} blit={}.{}) flush={}.{}ms busy={}.{}ms maxgap={}.{}ms overruns={} full={} on={} sweep={} bright={} init={:?} now={:?}",
                fps_x10 / 10,
                fps_x10 % 10,
                draw_ms_x10 / 10,
                draw_ms_x10 % 10,
                restore_x10 / 10,
                restore_x10 % 10,
                blit_x10 / 10,
                blit_x10 % 10,
                flush_ms_x10 / 10,
                flush_ms_x10 % 10,
                busy_ms_x10 / 10,
                busy_ms_x10 % 10,
                max_period_ms_x10 / 10,
                max_period_ms_x10 % 10,
                overruns,
                FULL_FLUSH,
                disp_on,
                sweep,
                bright,
                init,
                flushed
            );
            // In the animation demo the status is kept short so the frame loop stalls as little
            // as possible: SD lines only once, no touch/RTC/PMU lines.
            if DEMO != Demo::Anim {
                log_line!(
                    delay,
                    "TCH edges={} int_low={} reads={} errors={} dots={}",
                    touch::edges(),
                    touch::int_low(),
                    touch_reads,
                    touch_errors,
                    touch_test.as_ref().map_or(0, |t| t.dots)
                );
                log_line!(delay, "TCH first_press={:02X?} last={:02X?}", first_press_raw, last_raw);
            }
            if DEMO != Demo::Anim || first_status {
                for l in &sd_lines {
                    slog!(delay, "SD {}", l);
                }
            }
            if let Some(a) = anim.as_mut() {
                let w = a.window;
                let n = w.frames.max(1) as u64;
                let (gap_us, late, queue_min_ms) = audio.as_mut().map_or((0, 0, 0), |x| x.take_gap_stats());
                slog!(
                    delay,
                    "ANIM phase={} mode={} frames={} fetch={}.{}ms (max {}.{}) draw={}.{} flush={}.{} bad={} errors={} audiogap_max={}.{}ms late={} queue_min={}ms load={}ms@{}KB/s",
                    a.phase + 1,
                    a.mode_name(),
                    w.frames,
                    w.fetch_us / n / 1000,
                    w.fetch_us / n % 1000 / 100,
                    w.fetch_max_us / 1000,
                    w.fetch_max_us % 1000 / 100,
                    w.draw_us / n / 1000,
                    w.draw_us / n % 1000 / 100,
                    w.flush_us / n / 1000,
                    w.flush_us / n % 1000 / 100,
                    w.bad,
                    w.errors,
                    gap_us / 1000,
                    gap_us % 1000 / 100,
                    late,
                    queue_min_ms,
                    a.load_ms,
                    a.load_kbps
                );
                a.window = Default::default();
            }
            if DEMO != Demo::Anim {
                log_line!(
                    delay,
                    "SLEEP light={} last_cause={} last_slept={}ms (rtc chip {}s) psram_intact={} | deep: woke={} {}",
                    light_sleeps,
                    last_light,
                    last_light_ms,
                    last_light_rtc_s,
                    psram_ok,
                    woke_deep,
                    match &deep_wake {
                        Some((n, s, c)) => alloc::format!("#{n} cause={c} slept={s}s"),
                        None => alloc::string::String::from("-"),
                    }
                );
                log_line!(
                    delay,
                    "IMU {} accel=[{},{},{}]mg |a|={}mg rate={}Hz peak={}mg shakes={} errors={}",
                    imu_state,
                    imu_mg[0],
                    imu_mg[1],
                    imu_mg[2],
                    magnitude_mg(imu_mg),
                    imu_samples as u64 * 1000 / elapsed_ms.max(1),
                    shake.take_peak(),
                    shakes,
                    imu_errors
                );
                imu_samples = 0;
                log_line!(
                    delay,
                    "AUDIO i2s={:?} codec_probe={} codec_init={} pa={} played={} frames={} free={} dma_errors={}",
                    audio_err.unwrap_or("ok"),
                    codec_probe,
                    codec_init,
                    audio.as_ref().is_some_and(|a| a.pa_on()),
                    audio.as_ref().map_or(0, |a| a.played),
                    audio.as_ref().map_or(0, |a| a.frames),
                    audio.as_ref().map_or(0, |a| a.last_free),
                    audio.as_ref().map_or(0, |a| a.errors)
                );
                log_line!(
                    delay,
                    "RTC now={} boot={} action={} sets={} errors={} (UTC)",
                    DtStr(rtc_now),
                    DtStr(boot_time),
                    boot_action,
                    rtc_sets,
                    rtc_errors
                );
                log_line!(
                    delay,
                    "GESTURES tap={} left={} right={} up={} down={} last={:?}",
                    gestures.tap,
                    gestures.left,
                    gestures.right,
                    gestures.up,
                    gestures.down,
                    gestures.last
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
            }
            first_status = false;
            frames = 0;
            flush_us = 0;
            draw_us = 0;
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
