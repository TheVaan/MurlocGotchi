//! The question when the SD card answers but has no usable file system, and the formatting if the
//! player says yes. The screen needs no asset (the card with the assets is what is missing) and
//! shows both languages. Nothing is written without a tap on "Format"; "Skip" leaves the card as it
//! is and the game runs with its stand-ins.
use crate::audio::Audio;
use crate::display::{Display, Rect};
use crate::game::flush_full;
use crate::sd::{FormatFailure, SdFiles, UnformattedCard};
use crate::touch::{self, TouchTest};
use alloc::format;
use alloc::string::String;
use embedded_hal::i2c::I2c;
use esp_hal::{delay::Delay, time::Instant};
use murlocgotchi_hw_drivers::cst9217::{self, Cst9217};
use murlocgotchi_hw_drivers::gesture::Gesture;
use murlocgotchi_ui::format::{self, FormatChoice, FormatState};
use murlocgotchi_ui::Framebuffer;

/// How long the result stays on the screen.
const RESULT_MS: u64 = 2500;
/// While writing, the bar is redrawn at most this often (each redraw takes some 10 ms).
const PROGRESS_MS: u64 = 250;

fn now_ms() -> u64 {
    Instant::now().duration_since_epoch().as_micros() / 1000
}

fn show(disp: &mut Display, audio: &mut Option<Audio>, state: FormatState, mb: u32) {
    {
        let mut fb = Framebuffer::over(disp.fb(), true);
        format::draw(&mut fb, state, mb);
    }
    let _ = flush_full(disp, audio);
}

/// Wait `ms` milliseconds.
fn hold(ms: u64) {
    let delay = Delay::new();
    let end = now_ms() + ms;
    while now_ms() < end {
        delay.delay_millis(10);
    }
}

/// Ask, and format if the player says yes. Returns the card opened for files (empty) if it was
/// formatted, and a short note for the log.
pub fn offer<I2C: I2c>(
    disp: &mut Display,
    touch_dev: &mut Cst9217<I2C>,
    touch_test: &mut TouchTest,
    seen_edges: &mut u32,
    audio: &mut Option<Audio>,
    card: UnformattedCard,
    volume_id: u32,
) -> (Option<SdFiles>, String) {
    let mb = card.megabytes();
    show(disp, audio, FormatState::Ask, mb);

    let delay = Delay::new();
    let choice = loop {
        let now_us = Instant::now().duration_since_epoch().as_micros();
        let mut gesture = None;
        if touch::pending(seen_edges) {
            if let Ok(raw) = touch_dev.read_raw() {
                gesture = touch_test.handle(disp, cst9217::parse(&raw), now_us);
            }
        }
        if let Some(g) = touch_test.tick(disp, now_us) {
            gesture = Some(g);
        }
        if let Some(Gesture::Tap(p)) = gesture {
            if let Some(c) = format::choice_at(i32::from(p.x), i32::from(p.y)) {
                break c;
            }
        }
        delay.delay_millis(5);
    };
    if choice == FormatChoice::Skip {
        return (None, String::from("format skipped"));
    }

    show(disp, audio, FormatState::Working { permille: 0 }, mb);
    let mut last_ms = now_ms();
    let result = card.format(volume_id, &mut |done, total| {
        let now = now_ms();
        if now.saturating_sub(last_ms) >= PROGRESS_MS || done == total {
            last_ms = now;
            let permille = (u64::from(done) * 1000 / u64::from(total.max(1))) as u16;
            {
                let mut fb = Framebuffer::over(disp.fb(), true);
                format::draw_progress(&mut fb, permille);
            }
            let a = format::PROGRESS_AREA;
            let _ = disp.flush_rect(Rect::new(a.x, a.y, a.w, a.h));
        }
    });
    match result {
        Ok(files) => {
            show(disp, audio, FormatState::Done, mb);
            hold(RESULT_MS);
            (Some(files), String::from("card formatted"))
        }
        Err(FormatFailure::TooSmall) => {
            show(disp, audio, FormatState::TooSmall, mb);
            hold(RESULT_MS);
            (None, String::from("format: card too small"))
        }
        Err(FormatFailure::Card(why)) => {
            show(disp, audio, FormatState::Failed, mb);
            hold(RESULT_MS);
            (None, format!("format failed ({why})"))
        }
    }
}
