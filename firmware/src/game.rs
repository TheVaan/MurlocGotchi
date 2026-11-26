//! The game firmware: `murlocgotchi_core` (the rules) and `murlocgotchi_ui` (the screens) on the
//! board. This file only connects them to the hardware: touch in, pictures to the panel, sounds
//! to the speaker, the clock from the RTC chip, the PWR button.
//!
//! Drawing: the UI draws straight into the display's frame buffer. When anything but the
//! animation changes (`visual_signature`), the whole screen is drawn and sent; otherwise only the
//! animated area is drawn (with a clip rectangle) and sent, about ten times a second.
//!
//! Not in here yet (see docs/planung/05..08 and the phase 1 order): loading assets from the SD
//! card (the UI draws plain stand-ins without them), saving, the light-sleep power handling, and
//! playing sound files (the sounds are note sequences, see `sounds.rs`).
use crate::audio::Audio;
use crate::display::{Display, Rect};
use crate::sounds;
use crate::touch::{self, TouchTest};
use crate::Line;
use core::fmt::Write;
use embedded_hal::i2c::I2c;
use esp_hal::{delay::Delay, time::Instant};
use murlocgotchi_core::{Settings, XorShift32};
use murlocgotchi_hw_drivers::axp2101::Axp2101;
use murlocgotchi_hw_drivers::cst9217::{self, Cst9217};
use murlocgotchi_hw_drivers::gesture::Gesture;
use murlocgotchi_hw_drivers::pcf85063::{DateTime, Pcf85063};
use murlocgotchi_hw_drivers::power_button::{PowerButton, PowerEvent};
use murlocgotchi_hw_drivers::tca9554::{self, Tca9554};
use murlocgotchi_ui::{App, Assets, Event, Framebuffer, Renderer};

/// No asset files yet: every picture the UI asks for is missing, so it draws its stand-ins.
struct NoAssets;

impl Assets for NoAssets {
    fn get(&self, _path: &str) -> Option<&[u8]> {
        None
    }
}

/// Everything the game needs from the board.
pub struct Board<I2C> {
    pub disp: Display,
    pub touch: Cst9217<I2C>,
    pub rtc: Pcf85063<I2C>,
    pub pmu: Axp2101<I2C>,
    pub expander: Tca9554<I2C>,
    /// `None` if the audio path could not be started.
    pub audio: Option<Audio>,
    /// The codec answered and was initialised.
    pub audio_ok: bool,
    /// The time the RTC held at boot (or the build time if it held none), in UTC seconds.
    pub boot_unix: u64,
    /// Touch interrupts counted so far (the touch driver reads only after a new edge).
    pub seen_edges: u32,
}

/// One pass of the main loop: 30 per second.
const FRAME_US: u64 = 33_333;
/// The animated area is redrawn this often.
const ANIM_MS: u64 = 100;
/// The game catches up with the clock this often.
const CLOCK_TICK_MS: u64 = 1000;
/// The RTC chip is read again this often (the clock in between runs on the CPU timer).
const RTC_SYNC_MS: u64 = 60_000;
const LOG_MS: u64 = 10_000;

fn unix_at(base_unix: u64, base_ms: u64, ms: u64) -> u64 {
    base_unix + ms.saturating_sub(base_ms) / 1000
}

pub fn run<I2C: I2c>(mut b: Board<I2C>) -> ! {
    let delay = Delay::new();
    let now_us = || Instant::now().duration_since_epoch().as_micros();
    let now_ms = || now_us() / 1000;

    let mut app = App::new(Settings::default());
    let mut renderer = Renderer::new();
    let assets = NoAssets;
    let mut touch_test = TouchTest::gestures_only();
    let mut seen_edges = b.seen_edges;
    let mut rng = XorShift32::new((b.boot_unix as u32) ^ (now_us() as u32));
    let _ = b.disp.set_brightness(app.settings.brightness);

    // The clock: the RTC chip's time at a known moment of the CPU timer.
    let (mut base_unix, mut base_ms) = (b.boot_unix, now_ms());
    let mut rtc_synced_ms = base_ms;

    // The PWR button (read from the expander; a press that is still in progress is ignored).
    let mut pwr = PowerButton::new();
    pwr.ignore_until_release();
    let mut pwr_last_us = 0u64;
    let mut screen_off = false;

    // What the panel shows: the signature of the last full drawing and the time of the last
    // animation frame.
    let mut last_sig: Option<u64> = None;
    let mut last_anim_ms = 0u64;
    let mut last_clock_ms = 0u64;

    // Statistics for the log line.
    let (mut full_frames, mut part_frames, mut render_us, mut flush_us) = (0u32, 0u32, 0u64, 0u64);
    let (mut part_render_us, mut part_flush_us) = (0u64, 0u64);
    let (mut loops, mut overruns, mut max_loop_us, mut saves, mut gestures) = (0u32, 0u32, 0u64, 0u32, 0u32);
    let mut last_log_ms = base_ms;
    // Diagnosis of the band at the top of the panel: what the frame buffer holds in its top rows,
    // and whether sending to the panel ever failed.
    let mut top_samples = [0u16; 6];
    let (mut flush_errors, mut last_flush_err) = (0u32, "-");

    // Carry out what the UI asks for.
    macro_rules! apply {
        ($events:expr) => {{
            for e in $events {
                match e {
                    Event::Sound(name) => {
                        let ok = b.audio_ok && app.settings.sound_on;
                        if let (Some(a), Some(n), true) = (b.audio.as_mut(), sounds::notes(name), ok) {
                            a.play(n, now_us());
                        }
                    }
                    Event::Save => saves += 1,
                    Event::BrightnessChanged(v) => {
                        let _ = b.disp.set_brightness(v);
                    }
                    Event::VolumeChanged(_) => {} // the synthesizer has a fixed level for now
                    Event::ClockSet(unix) => {
                        let _ = b.rtc.set(&DateTime::from_unix(unix));
                        base_unix = unix;
                        base_ms = now_ms();
                        rtc_synced_ms = base_ms;
                    }
                }
            }
        }};
    }

    loop {
        let loop_start = now_us();
        if let Some(a) = b.audio.as_mut() {
            a.service(loop_start);
        }
        let ms = loop_start / 1000;
        let unix = unix_at(base_unix, base_ms, ms);

        // --- PWR button: short = screen off or on, long = switch the board off ---
        if loop_start.saturating_sub(pwr_last_us) >= 10_000 {
            pwr_last_us = loop_start;
            if let Ok(input) = b.expander.read_input() {
                match pwr.update(ms as u32, tca9554::pwr_pressed(input)) {
                    Some(PowerEvent::Short) => {
                        screen_off = !screen_off;
                        let _ = b.disp.display_on(!screen_off);
                        app.set_screen_off(screen_off);
                        last_sig = None; // draw everything again when the screen comes back
                    }
                    Some(PowerEvent::Long) => {
                        let _ = b.disp.display_on(false);
                        let _ = b.pmu.shutdown();
                        delay.delay_millis(1500);
                        // still running (USB power): carry on
                        let _ = b.disp.display_on(!screen_off);
                    }
                    None => {}
                }
            }
        }

        // --- touch: read after an interrupt, turn the reports into taps and swipes ---
        let mut gesture: Option<Gesture> = None;
        if touch::pending(&mut seen_edges) {
            if let Ok(raw) = b.touch.read_raw() {
                gesture = touch_test.handle(&mut b.disp, cst9217::parse(&raw), loop_start);
            }
        }
        if let Some(g) = touch_test.tick(&mut b.disp, loop_start) {
            gesture = Some(g);
        }
        if let Some(g) = gesture {
            gestures += 1;
            if screen_off {
                // a touch wakes the screen; it does nothing else
                screen_off = false;
                let _ = b.disp.display_on(true);
                app.set_screen_off(false);
                last_sig = None;
            } else {
                let events = app.handle(g, unix, ms, &mut rng);
                apply!(events);
            }
        }

        // --- the game catches up with the clock ---
        if ms.saturating_sub(last_clock_ms) >= CLOCK_TICK_MS {
            last_clock_ms = ms;
            if ms.saturating_sub(rtc_synced_ms) >= RTC_SYNC_MS {
                if let Ok(Some(dt)) = b.rtc.read() {
                    if dt.is_plausible() {
                        base_unix = dt.to_unix();
                        base_ms = ms;
                    }
                }
                rtc_synced_ms = ms;
            }
            let events = app.update(unix_at(base_unix, base_ms, ms), ms, &mut rng);
            apply!(events);
        }

        // --- the picture ---
        if !screen_off {
            let unix = unix_at(base_unix, base_ms, ms);
            let sig = app.visual_signature(unix);
            if last_sig != Some(sig) {
                let t0 = Instant::now();
                {
                    let mut fb = Framebuffer::over(b.disp.fb(), true);
                    renderer.render(&app, &mut fb, &assets, unix, ms);
                }
                let t1 = Instant::now();
                if let Err(e) = b.disp.flush() {
                    flush_errors += 1;
                    last_flush_err = e;
                }
                render_us += (t1 - t0).as_micros();
                for (k, y) in [0usize, 20, 40, 60, 80, 100].iter().enumerate() {
                    top_samples[k] = b.disp.fb()[y * 466 + 233];
                }
                flush_us += t1.elapsed().as_micros();
                full_frames += 1;
                last_sig = Some(sig);
                last_anim_ms = ms;
            } else if ms.saturating_sub(last_anim_ms) >= ANIM_MS {
                if let Some(area) = app.animated_area(ms) {
                    let t0 = Instant::now();
                    {
                        let mut fb = Framebuffer::over(b.disp.fb(), true);
                        fb.set_clip(Some((area.x, area.y, area.w, area.h)));
                        renderer.render(&app, &mut fb, &assets, unix, ms);
                    }
                    let t1 = Instant::now();
                    if let Err(e) = b.disp.flush_rect(Rect::new(area.x, area.y, area.w, area.h)) {
                        flush_errors += 1;
                        last_flush_err = e;
                    }
                    part_render_us += (t1 - t0).as_micros();
                    part_flush_us += t1.elapsed().as_micros();
                    part_frames += 1;
                    last_anim_ms = ms;
                }
            }
        }

        // --- a status line every few seconds (timings are averages in microseconds) ---
        if ms.saturating_sub(last_log_ms) >= LOG_MS {
            last_log_ms = ms;
            let mut line = Line::new();
            let _ = write!(
                line,
                "game {:?} unix={} full={} (draw {}us flush {}us) part={} (draw {}us flush {}us) loops={} over={} maxloop={}us gest={} saves={} fb_top(y0,20,40,60,80,100)={:04x?} flush_err={} ({})\r\n",
                app.scene(),
                unix_at(base_unix, base_ms, ms),
                full_frames,
                render_us / u64::from(full_frames.max(1)),
                flush_us / u64::from(full_frames.max(1)),
                part_frames,
                part_render_us / u64::from(part_frames.max(1)),
                part_flush_us / u64::from(part_frames.max(1)),
                loops,
                overruns,
                max_loop_us,
                gestures,
                saves,
                top_samples,
                flush_errors,
                last_flush_err,
            );
            line.emit();
            delay.delay_millis(20);
            (full_frames, part_frames, render_us, flush_us, part_render_us, part_flush_us) = (0, 0, 0, 0, 0, 0);
            (loops, overruns, max_loop_us) = (0, 0, 0);
        }

        // --- wait for the next frame, keeping the sound buffer topped up ---
        let deadline = loop_start + FRAME_US;
        loops += 1;
        let busy = now_us().saturating_sub(loop_start);
        max_loop_us = max_loop_us.max(busy);
        if busy > FRAME_US {
            overruns += 1;
        }
        while now_us() < deadline {
            if let Some(a) = b.audio.as_mut() {
                a.service(now_us());
            }
            delay.delay_micros(300);
        }
    }
}
