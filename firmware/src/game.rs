//! The game firmware: `murlocgotchi_core` (the rules) and `murlocgotchi_ui` (the screens) on the
//! board. This file only connects them to the hardware: touch in, pictures to the panel, sounds
//! to the speaker, the clock from the RTC chip, the PWR button.
//!
//! Drawing: the UI draws straight into the display's frame buffer. When anything but the
//! animation changes (`visual_signature`), the whole screen is drawn and sent; otherwise only the
//! animated area is drawn (with a clip rectangle) and sent, about ten times a second (thirty times
//! while the fishing game runs, which asks for a small area around the fish).
//!
//! Saving: the game and the settings are written to a ring of flash sectors (`store.rs`) a few
//! seconds after something changed, every five minutes, before the screen goes off and before the
//! board switches itself off. At the start the newest valid save is loaded and the time that
//! passed meanwhile (the RTC chip runs while the board is off) is played through with the rules
//! for a device that was off.
//!
//! Power: PWR short = save, screen and display rail off, then light sleep in naps of 100 ms with
//! the PWR button and the touch controller polled between them (neither can wake the chip by
//! itself reliably: the button only reaches the ESP32 over I2C). On waking, the clock is read from
//! the RTC chip and the game catches up as a device that was off (`App::resume`), with the screen
//! still counted as off, so the night rule sees the time spent asleep. PWR for 3 s = switch the
//! board off. After 30 s without a touch the panel is dimmed to 25 % (burn-in); the touch that
//! brings the light back, and the touch that wakes the screen, are not game actions.
//!
//! Assets: pictures come from the SD card through a cache in PSRAM (`CachedAssets` over `SdFiles`).
//! What a game needs right away is loaded before drawing (at the start and whenever the area, the
//! stage or the skin changes); anything else is read on first use. Without a card, or without a
//! file, the UI draws plain stand-ins and the game runs as before.
//!
//! Sounds: the sound file `snd/<name>.mgs` from the card (16 kHz PCM, scaled by the volume
//! setting); without a card or a usable file the note sequences of `sounds.rs` are played.
use crate::audio::Audio;
use crate::display::{Display, Rect};
use crate::sleep;
use crate::sounds;
use crate::store::Store;
use crate::touch::{self, TouchTest};
use crate::Line;
use core::fmt::Write;
use embedded_hal::i2c::I2c;
use esp_hal::{delay::Delay, time::Instant};
use murlocgotchi_core::save::SaveData;
use murlocgotchi_core::{LoadError, Settings, XorShift32};
use murlocgotchi_hw_drivers::axp2101::Axp2101;
use murlocgotchi_hw_drivers::co5300;
use murlocgotchi_hw_drivers::cst9217::{self, Cst9217};
use murlocgotchi_hw_drivers::gesture::Gesture;
use murlocgotchi_hw_drivers::pcf85063::{DateTime, Pcf85063};
use murlocgotchi_hw_drivers::power_button::{PowerButton, PowerEvent};
use murlocgotchi_hw_drivers::tca9554::{self, Tca9554};
use murlocgotchi_ui::{installed_skins, preload_paths, preload_plan, preload_rare, App, Scene, Assets, Battery, CachedAssets, Event, Framebuffer, LoadingScreen, Renderer};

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
    /// The flash chip, for the saved game.
    pub flash: esp_hal::peripherals::FLASH<'static>,
    /// The chip's sleep controller, for the light sleep.
    pub lpwr: esp_hal::rtc_cntl::Rtc<'static>,
    /// The SD card with the asset files, if one could be opened.
    pub sd: Option<crate::sd::SdFiles>,
    /// A card that answers but has no file system: the player is asked whether to format it.
    pub unformatted: Option<crate::sd::UnformattedCard>,
    /// What the card start said (card type and size, or why there is none).
    pub sd_note: alloc::string::String,
    /// The receiving end of the USB line: files are copied to the card over it.
    pub usb: crate::usb_transfer::UsbLink,
}

/// One pass of the main loop: 30 per second.
const FRAME_US: u64 = 33_333;
/// The game catches up with the clock this often.
const CLOCK_TICK_MS: u64 = 1000;
/// The RTC chip is read again this often (the clock in between runs on the CPU timer).
const RTC_SYNC_MS: u64 = 60_000;
/// After something changed, wait this long before writing to flash (several actions in a row
/// become one write; a write stalls the loop for a moment).
const SAVE_DEBOUNCE_MS: u64 = 10_000;
/// While loading, the pulsing rune is redrawn at most this often.
const LOADING_FRAME_MS: u64 = 100;
/// A save is made at least this often while a game exists.
const SAVE_EVERY_MS: u64 = 300_000;
/// Run the power-loss self test of the store once after the start (it also reports in the log).
const SAVE_SELFTEST: bool = false;
/// The status line of the log comes this often.
const LOG_MS: u64 = 10_000;
/// The status log (the start line, the periodic lines and the statistics behind them) exists only
/// in development builds: the cargo feature `status-log`, on by default, off for the production
/// image (`--no-default-features`). Each line and its pause stalls the main loop for 70 to 95 ms,
/// which shows as a hiccup of the animation. A constant instead of `#[cfg]` blocks: the compiler
/// removes the code when it is false and still checks it in both configurations.
const STATUS_LOG: bool = cfg!(feature = "status-log");
/// The asset cache holds at most this many bytes in PSRAM (a background is 0.43 MB, a creature
/// set about 0.3 MB; the frame buffer and the drawing buffers take about 1.1 MB besides).
const CACHE_BYTES: usize = 3 * 1024 * 1024;
/// In light sleep the chip naps this long at a time, then looks at the PWR button and the touch
/// controller. Reaction time of the wake-up is at most this long (plus the panel start).
const NAP_MS: u64 = 100;
/// Without a touch for this long the panel is dimmed ...
const DIM_AFTER_MS: u64 = 30_000;
/// ... to this share of the brightness setting.
const DIM_PERCENT: u8 = 25;
/// A gesture counts as the end of the touch that woke or undimmed the screen if it comes within
/// this time of the last touch report of that touch.
const SWALLOW_MS: u64 = 500;

/// The gain for sound files (256 = unchanged) at a volume of 0 to 100. The generated placeholder
/// sounds peak at about 13100; at the default volume of 70 they get a peak of about 5800, some
/// 4 dB above the notes of the synthesizer (peak 3500), which the owner found fine on the speaker.
/// Other sound sets will want their own calibration.
fn sound_gain(volume: u8) -> u16 {
    u16::from(volume.min(100)) * 163 / 100
}

/// Send the whole picture in strips and top up the sound buffer in between: sent in one piece it
/// takes 36 ms, and the sound ring holds only 64 ms.
pub(crate) fn flush_full(disp: &mut Display, audio: &mut Option<Audio>) -> Result<(), &'static str> {
    const STRIP: i32 = 118; // rows per strip, an even number (the panel wants even starts)
    let mut y = 0;
    while y < 466 {
        let h = (466 - y).min(STRIP);
        disp.flush_rect(Rect::new(0, y, 466, h))?;
        if let Some(a) = audio.as_mut() {
            a.service(Instant::now().duration_since_epoch().as_micros());
        }
        y += h;
    }
    Ok(())
}

/// A file that can wait is loaded after the player has not touched the screen for this long.
const LAZY_QUIET_MS: u64 = 400;

/// How often the battery is read. The power chip must not be asked more than about every 2 s (the
/// panel flickers), and the charge hardly changes in ten.
const BATTERY_MS: u64 = 10_000;

/// The charge and charging state, or `None` without a battery (running from USB alone) or when the
/// chip does not answer.
fn read_battery<I2C: I2c>(pmu: &mut Axp2101<I2C>) -> Option<Battery> {
    if !pmu.battery_present().ok()? {
        return None;
    }
    Some(Battery { percent: pmu.battery_percent().ok()?, charging: pmu.is_charging().unwrap_or(false) })
}

fn unix_at(base_unix: u64, base_ms: u64, ms: u64) -> u64 {
    base_unix + ms.saturating_sub(base_ms) / 1000
}

pub fn run<I2C: I2c>(mut b: Board<I2C>) -> ! {
    let delay = Delay::new();
    let now_us = || Instant::now().duration_since_epoch().as_micros();
    let now_ms = || now_us() / 1000;
    // Wait `$ms` milliseconds (a pause after a log line) and keep the sound buffer topped up.
    macro_rules! pause_ms {
        ($ms:expr) => {{
            let end = now_us() + $ms * 1000;
            while now_us() < end {
                if let Some(a) = b.audio.as_mut() {
                    a.service(now_us());
                }
                delay.delay_micros(300);
            }
        }};
    }

    // The loading screen first, so there is something to look at while everything is read.
    let mut loading = LoadingScreen::new();
    {
        let mut fb = Framebuffer::over(b.disp.fb(), true);
        loading.draw_background(&mut fb);
        loading.draw_rune(&mut fb, now_ms());
    }
    let _ = b.disp.flush();

    let (mut store, found) = Store::open(b.flash);
    let mut renderer = Renderer::new();
    let mut touch_test = TouchTest::gestures_only();
    let mut seen_edges = b.seen_edges;
    let mut sd_note = core::mem::take(&mut b.sd_note);
    // A card without a file system: ask whether to format it (never without the player's yes).
    if let Some(card) = b.unformatted.take() {
        let volume_id = (b.boot_unix as u32) ^ (now_us() as u32);
        let (files, note) = crate::format_card::offer(&mut b.disp, &mut b.touch, &mut touch_test, &mut seen_edges, &mut b.audio, card, volume_id);
        b.sd = files;
        sd_note.push_str("; ");
        sd_note.push_str(&note);
        let _ = b.disp.flush();
    }
    let assets = CachedAssets::new(b.sd.take(), CACHE_BYTES);
    let mut rng = XorShift32::new((b.boot_unix as u32) ^ (now_us() as u32));

    // Continue the saved game, or start a new one. The time since the save is played through with
    // the rules for a device that was off; the board counts as awake again afterwards.
    let load_note = match &found {
        Ok(l) => alloc::format!("loaded seq {} from slot {}", l.seq, l.slot),
        Err(LoadError::Empty) => alloc::string::String::from("nothing saved: new game"),
        Err(LoadError::NewerVersion(v)) => alloc::format!("save of a newer version ({v}): notice, nothing is written unless the player erases it"),
        Err(e) => alloc::format!("save not readable ({e:?}): notice, nothing is written unless the player erases it"),
    };
    let mut app = match found {
        Ok(l) => App::with_game(l.data.game, l.data.settings),
        // a save of a newer version: language, then the choice to play without saving or erase it
        Err(LoadError::NewerVersion(_)) => App::newer_save_start(Settings::default()),
        // a save of an older version or a damaged one: never replaced silently, the same choice
        // with its own wording
        Err(e) if e.keeps_old_save() => App::unreadable_save_start(Settings::default()),
        // nothing saved: the very first start, the language is asked first
        Err(_) => App::first_start(Settings::default()),
    };
    // Only the skin colors that are on the card can hatch (a card with all of them: any of them).
    app.set_skin_pool(installed_skins(&assets));
    app.refresh_creature_meta(&assets);
    // Load what the game needs right away (a stall of about a second, before the first picture).
    let mut preload_key = app.game.as_ref().map(|g| (g.area.index(), g.stage, g.skin));
    // Files that can wait (the other animations of the stage): loaded one by one when the game
    // has time, so a change of stage does not stall it for long. After the start these are the rare
    // ones that the preload left out (the stunned look, the evolve animation, the grown-up form),
    // without those the meta file says the creature does not have.
    let mut lazy_files: alloc::vec::Vec<alloc::string::String> = preload_rare(app.game.as_ref(), &assets);
    lazy_files.retain(|p| !app.creature_meta().says_missing(p));
    // The rune keeps pulsing while the files are read: the card reports after every piece it reads.
    let mut preload_ms = {
        let t = Instant::now();
        let mut last_frame_ms = 0u64;
        assets.prefetch_with(preload_paths(app.game.as_ref(), &assets).iter().map(alloc::string::String::as_str), &mut || {
            let ms = now_ms();
            if ms.saturating_sub(last_frame_ms) >= LOADING_FRAME_MS {
                last_frame_ms = ms;
                {
                    let mut fb = Framebuffer::over(b.disp.fb(), true);
                    loading.draw_rune(&mut fb, ms);
                }
                let r = LoadingScreen::BOX;
                let _ = b.disp.flush_rect(Rect::new(r.x, r.y, r.w, r.h));
            }
        });
        t.elapsed().as_millis()
    };
    drop(loading);
    // The proportional font of the card, if the card has font files (the preload read them): from
    // here on all text is drawn with it. Without files nothing changes, the built-in font stays.
    renderer.load_fonts(&assets);
    sd_note.push_str(&alloc::format!("; font {:?}", renderer.font_sizes()));
    let start_events = {
        let ms = now_ms();
        let events = app.resume(b.boot_unix, ms, &mut rng);
        app.set_screen_off(false);
        events
    };
    let _ = b.disp.set_brightness(app.settings.brightness);

    // The clock: the RTC chip's time at a known moment of the CPU timer.
    let (mut base_unix, mut base_ms) = (b.boot_unix, now_ms());
    let mut rtc_synced_ms = base_ms;

    // The PWR button (read from the expander; a press that is still in progress is ignored).
    let mut pwr = PowerButton::new();
    pwr.ignore_until_release();
    let mut pwr_last_us = 0u64;
    let mut sleeps = 0u32;

    // Dimming and the touch that is not a game action: `dimmed` while the panel is at 25 %;
    // `swallow` from the first report of a touch that woke the screen or undimmed it until its
    // gesture has been dropped (`swallow_edge_ms` = the last report of that touch).
    let mut dimmed = false;
    let mut last_touch_ms = now_ms();
    let (mut swallow, mut swallow_edge_ms) = (false, 0u64);

    // What the panel shows: the signature of the last full drawing and the time of the last
    // animation frame.
    let mut last_sig: Option<u64> = None;
    let mut last_anim_ms = 0u64;
    let mut last_clock_ms = 0u64;
    let mut last_battery_ms: Option<u64> = None;

    // Statistics for the log line.
    let (mut full_frames, mut part_frames, mut render_us, mut flush_us) = (0u32, 0u32, 0u64, 0u64);
    let (mut part_render_us, mut part_flush_us) = (0u64, 0u64);
    let (mut loops, mut overruns, mut max_loop_us, mut gestures) = (0u32, 0u32, 0u64, 0u32);
    let mut last_log_ms = base_ms;
    let (mut save_pending, mut last_save_ms, mut save_us, mut save_max_us) = (false, base_ms, 0u64, 0u64);
    let mut last_save_err = "-";
    if STATUS_LOG {
        let mut line = Line::new();
        let _ = write!(line, "game start: {} (store: {} slots from {}, writable {})\r\n", load_note, store.slots(), store.source, store.writable());
        line.emit();
        pause_ms!(20);
    }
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
                        if let (Some(a), true) = (b.audio.as_mut(), b.audio_ok && app.settings.sound_on) {
                            // the sound file from the card, scaled by the volume; the note
                            // sequence of the synthesizer when there is no (usable) file
                            let gain = sound_gain(app.settings.volume);
                            let from_card = assets.get(&alloc::format!("snd/{name}.mgs")).is_some_and(|file| a.play_pcm(file, gain, now_us()));
                            if !from_card {
                                if let Some(n) = sounds::notes(name) {
                                    a.play(n, now_us());
                                }
                            }
                        }
                    }
                    Event::Save => save_pending = true,
                    Event::EraseSave => {
                        // the player chose it: the sectors are erased (about a second), then the
                        // new game saves like any other
                        let note = match store.erase_all() {
                            Ok(()) => "-",
                            Err(e) => e,
                        };
                        if note != "-" {
                            store.errors += 1;
                        }
                        last_save_err = note;
                    }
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

    apply!(start_events);
    // the start melody, now that the settings (sound on or off, volume) and the sounds are loaded
    apply!(alloc::vec![Event::Sound("startup")]);

    // Diagnosis: simulate power losses in the middle of a write on the real flash.
    let selftest_note = if SAVE_SELFTEST {
        match app.game.as_ref() {
            Some(g) => {
                let data = SaveData { game: g.clone(), settings: app.settings };
                let (ok, bad) = store.selftest(&data);
                alloc::format!("selftest {ok} cuts survived, {bad} failed (seq now {})", store.sequence())
            }
            None => alloc::string::String::from("selftest skipped (no game)"),
        }
    } else {
        alloc::string::String::from("-")
    };

    // Write the game to flash now (not while a sound plays: the write blocks for a moment).
    macro_rules! save_now {
        () => {{
            if !store.writable() {
                // an unreadable save (newer, older, damaged) stays untouched: playing without saving
                save_pending = false;
                last_save_ms = now_ms();
            } else if let Some(game) = app.game.as_ref() {
                let data = SaveData { game: game.clone(), settings: app.settings };
                let t = Instant::now();
                match store.save(&data) {
                    Ok(()) => last_save_err = "-",
                    Err(e) => {
                        store.errors += 1;
                        last_save_err = e;
                    }
                }
                if STATUS_LOG {
                    let us = t.elapsed().as_micros();
                    save_us += us;
                    save_max_us = save_max_us.max(us);
                }
                save_pending = false;
                last_save_ms = now_ms();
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

        // --- the computer wants to copy files to the card over USB ---
        let hello = b.usb.poll_hello();
        // --- a line of the developer console (level 5, xp 500 ...): the answer goes back as text ---
        while let Some(line) = b.usb.take_console() {
            let (answer, events) = app.console(&line);
            crate::usb_transfer::reply(&answer);
            apply!(events);
        }
        if let Some((files, bytes)) = hello {
            save_now!();
            dimmed = false;
            let _ = b.disp.set_brightness(app.settings.brightness);
            assets.with_source(|sd| crate::usb_transfer::run(&mut b.usb, sd, files, bytes, &mut b.disp, app.settings.language, &delay));
            // only back here when there is no card: draw the game again
            last_sig = None;
            continue;
        }

        // --- PWR button: short = light sleep (screen off), long = switch the board off ---
        if loop_start.saturating_sub(pwr_last_us) >= 10_000 {
            pwr_last_us = loop_start;
            if let Ok(input) = b.expander.read_input() {
                match pwr.update(ms as u32, tca9554::pwr_pressed(input)) {
                    Some(PowerEvent::Short) => {
                        // The night rule must know the screen is off, and a murloc put to bed
                        // by it must be in the save.
                        app.set_screen_off(true);
                        save_now!();
                        if let Some(a) = b.audio.as_mut() {
                            a.shutdown_pa();
                        }
                        let _ = b.disp.display_on(false);
                        let _ = b.disp.write_cmd(0x10, &[]); // sleep in
                        let _ = b.pmu.disable_display_rail();
                        touch::wait_idle(&delay);
                        // The press that sent us to sleep must not wake us again: clear what the
                        // PMU has latched of it (the short-press flag only comes on release).
                        delay.delay_millis(50);
                        let _ = b.pmu.poll_button();
                        // Nap, then look at the PWR button (only readable over I2C) and at the
                        // touch controller: the INT pulse that ends a nap can be over by the
                        // time we look, so the controller is asked whether a finger is down.
                        // A short press can start and end between two looks at the pin, so the
                        // PMU's latched press flag is read as well (it holds until read).
                        let by_touch = loop {
                            sleep::light_sleep(&mut b.lpwr, NAP_MS);
                            if b.expander.read_input().is_ok_and(tca9554::pwr_pressed)
                                || b.pmu.poll_button().is_ok_and(|e| e.is_some())
                            {
                                break false;
                            }
                            if touch::int_low() || b.touch.read_raw().is_ok_and(|r| cst9217::parse(&r).is_some()) {
                                break true;
                            }
                        };
                        // Awake: display rail, panel reset and init, then the clock from the RTC
                        // chip (the CPU timer is not reliable across the sleep).
                        let _ = b.pmu.enable_display_rail(3300);
                        delay.delay_millis(20);
                        let _ = b.disp.init(&delay);
                        let _ = b.disp.set_brightness(app.settings.brightness);
                        dimmed = false;
                        let wake_ms = now_ms();
                        if let Ok(Some(dt)) = b.rtc.read() {
                            if dt.is_plausible() {
                                base_unix = dt.to_unix();
                                base_ms = wake_ms;
                            }
                        }
                        rtc_synced_ms = wake_ms;
                        // Catch up with the screen still counted as off (the night rule), then
                        // turn it on (that wakes a murloc the night rule put to bed).
                        let events = app.resume(unix_at(base_unix, base_ms, wake_ms), wake_ms, &mut rng);
                        app.set_screen_off(false);
                        apply!(events);
                        // The press that woke us (and its release), or the rest of the touch that
                        // woke us, must not count as an action.
                        if by_touch {
                            (swallow, swallow_edge_ms) = (true, wake_ms);
                        } else {
                            pwr.ignore_until_release();
                        }
                        seen_edges = touch::edges();
                        last_touch_ms = wake_ms;
                        last_clock_ms = wake_ms;
                        last_battery_ms = None; // read the battery again right away
                        last_sig = None; // draw everything again
                        sleeps += 1;
                        continue;
                    }
                    Some(PowerEvent::Long) => {
                        // The night rule must know the screen is off while the board is off.
                        app.set_screen_off(true);
                        save_now!();
                        let _ = b.disp.display_on(false);
                        let _ = b.pmu.shutdown();
                        delay.delay_millis(1500);
                        // still running (USB power): carry on
                        app.set_screen_off(false);
                        let _ = b.disp.display_on(true);
                    }
                    None => {}
                }
            }
        }

        // --- touch: read after an interrupt, turn the reports into taps and swipes ---
        let mut gesture: Option<Gesture> = None;
        if touch::pending(&mut seen_edges) {
            last_touch_ms = ms;
            if dimmed {
                // the first touch after dimming only brings the light back
                dimmed = false;
                let _ = b.disp.set_brightness(app.settings.brightness);
                swallow = true;
            }
            if swallow {
                swallow_edge_ms = ms;
            }
            if let Ok(raw) = b.touch.read_raw() {
                gesture = touch_test.handle(&mut b.disp, cst9217::parse(&raw), loop_start);
            }
        }
        if let Some(g) = touch_test.tick(&mut b.disp, loop_start) {
            gesture = Some(g);
        }
        if let Some(g) = gesture {
            gestures += 1;
            if swallow && ms.saturating_sub(swallow_edge_ms) < SWALLOW_MS {
                swallow = false;
            } else {
                swallow = false;
                let events = app.handle(g, unix, ms, &mut rng);
                apply!(events);
            }
        }

        // --- dim the panel after a while without a touch ---
        if !dimmed && ms.saturating_sub(last_touch_ms) >= DIM_AFTER_MS {
            dimmed = true;
            let _ = b.disp.set_brightness(co5300::dimmed_level(app.settings.brightness, DIM_PERCENT));
        }

        // --- the mini game moves on (does nothing in any other scene) ---
        let events = app.tick(ms, &mut rng);
        apply!(events);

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

        // --- the battery: read every few seconds; the screen shows it ---
        if last_battery_ms.is_none_or(|t| ms.saturating_sub(t) >= BATTERY_MS) {
            last_battery_ms = Some(ms);
            app.set_battery(read_battery(&mut b.pmu));
        }

        // --- saving: a few seconds after a change, and at least every five minutes ---
        let idle_audio = b.audio.as_ref().is_none_or(|a| !a.is_busy());
        let due = (save_pending && ms.saturating_sub(last_save_ms) >= SAVE_DEBOUNCE_MS) || ms.saturating_sub(last_save_ms) >= SAVE_EVERY_MS;
        if due && idle_audio && app.game.is_some() {
            save_now!();
        }

        // --- the picture ---
        // A new area, stage or skin needs other files: load them first, not in the middle of the
        // drawing (one stall instead of many).
        let key = app.game.as_ref().map(|g| (g.area.index(), g.stage, g.skin));
        if key != preload_key {
            preload_key = key;
            let t = Instant::now();
            let (now, later) = preload_plan(app.game.as_ref(), &assets);
            assets.prefetch(now.iter().map(alloc::string::String::as_str));
            lazy_files = later;
            app.refresh_creature_meta(&assets);
            lazy_files.retain(|p| !app.creature_meta().says_missing(p));
            preload_ms = t.elapsed().as_millis();
            // a hatching animation must not run out while the pictures load
            if preload_ms > 100 {
                app.restart_hatch(now_ms());
            }
            last_sig = None;
        }
        let unix = unix_at(base_unix, base_ms, ms);
        let sig = app.visual_signature(unix);
        if last_sig != Some(sig) {
            let t0 = Instant::now();
            {
                let mut fb = Framebuffer::over(b.disp.fb(), true);
                let audio = &mut b.audio;
                renderer.render_with(&app, &mut fb, &assets, unix, ms, &mut || {
                    if let Some(a) = audio.as_mut() {
                        a.service(Instant::now().duration_since_epoch().as_micros());
                    }
                });
            }
            let t1 = Instant::now();
            if let Err(e) = flush_full(&mut b.disp, &mut b.audio) {
                flush_errors += 1;
                last_flush_err = e;
            }
            if STATUS_LOG {
                render_us += (t1 - t0).as_micros();
                for (k, y) in [0usize, 20, 40, 60, 80, 100].iter().enumerate() {
                    top_samples[k] = b.disp.fb()[y * 466 + 233];
                }
                flush_us += t1.elapsed().as_micros();
                full_frames += 1;
            }
            last_sig = Some(sig);
            last_anim_ms = ms;
            app.mark_drawn();
        } else if ms.saturating_sub(last_anim_ms) >= app.animation_interval_ms() {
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
                if STATUS_LOG {
                    part_render_us += (t1 - t0).as_micros();
                    part_flush_us += t1.elapsed().as_micros();
                    part_frames += 1;
                }
                last_anim_ms = ms;
                app.mark_drawn();
            }
        }

        // --- one of the files that can wait, when nothing is going on ---
        if !lazy_files.is_empty() && ms.saturating_sub(last_touch_ms) >= LAZY_QUIET_MS && idle_audio && matches!(app.scene(), Scene::Main | Scene::Egg) {
            let path = lazy_files.remove(0);
            assets.prefetch([path.as_str()]);
        }

        // --- a status line every few seconds (timings are averages in microseconds) ---
        if STATUS_LOG && ms.saturating_sub(last_log_ms) >= LOG_MS {
            last_log_ms = ms;
            let mut line = Line::new();
            let _ = write!(
                line,
                "game {:?} unix={} full={} (draw {}us flush {}us) part={} (draw {}us flush {}us) loops={} over={} maxloop={}us gest={} sleeps={} dim={} saved={} (write {}us, longest {}us, errors {}, last {}, seq {}) fb_top(y0,20,40,60,80,100)={:04x?} flush_err={} ({}) start=[{}] {} battery={:?}\r\n",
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
                sleeps,
                dimmed,
                store.saves,
                save_us / u64::from(store.saves.max(1)),
                save_max_us,
                store.errors,
                last_save_err,
                store.sequence(),
                top_samples,
                flush_errors,
                last_flush_err,
                load_note,
                selftest_note,
                app.battery(),
            );
            line.emit();
            pause_ms!(20);
            let cs = assets.stats();
            let (files, kb, read_ms, fails) = assets.with_source(|s| s.as_ref().map_or((0, 0, 0, 0), |f| (f.files_read, f.bytes_read / 1024, f.read_us / 1000, f.failures)));
            let (audio_gap_us, audio_late, audio_min_queue_ms) = b.audio.as_mut().map_or((0, 0, 0), |a| a.take_gap_stats());
            let mut line = Line::new();
            let _ = write!(
                line,
                "assets cache: hits={} loads={} missing={} evicted={} held={}KB | card: {} files {}KB in {}ms, failures {}, last preload {}ms | audio: longest gap {}ms, late {}, least queued {}ms | {}",
                cs.hits,
                cs.loads,
                cs.missing,
                cs.evictions,
                assets.used() / 1024,
                files,
                kb,
                read_ms,
                fails,
                preload_ms,
                audio_gap_us / 1000,
                audio_late,
                audio_min_queue_ms,
                sd_note,
            );
            let _ = line.write_str("
");
            line.emit();
            pause_ms!(20);
            (full_frames, part_frames, render_us, flush_us, part_render_us, part_flush_us) = (0, 0, 0, 0, 0, 0);
            (loops, overruns, max_loop_us) = (0, 0, 0);
        }

        // --- wait for the next frame, keeping the sound buffer topped up ---
        let deadline = loop_start + FRAME_US;
        if STATUS_LOG {
            loops += 1;
            let busy = now_us().saturating_sub(loop_start);
            max_loop_us = max_loop_us.max(busy);
            if busy > FRAME_US {
                overruns += 1;
            }
        }
        while now_us() < deadline {
            if let Some(a) = b.audio.as_mut() {
                a.service(now_us());
            }
            delay.delay_micros(300);
        }
    }
}
