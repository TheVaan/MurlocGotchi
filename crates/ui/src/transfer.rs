//! The screen while asset files are copied to the SD card over USB: the loading screen (white
//! marble, the pulsing blue rune) with a progress bar under the rune.
use crate::fb::{rgb565, Framebuffer};
use crate::i18n::{tr, Key};
use crate::layout::{Rect, CENTER_X};
use crate::loading::LoadingScreen;
use crate::text::draw_text_centered;
use alloc::format;
use alloc::string::String;
use murlocgotchi_core::Language;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferStatus {
    Working,
    Done,
    Failed,
}

/// What the screen shows.
#[derive(Debug, Clone, Copy)]
pub struct TransferView<'a> {
    pub status: TransferStatus,
    pub files_done: u32,
    pub files_total: u32,
    pub bytes_done: u32,
    pub bytes_total: u32,
    /// Why it failed (short, letters and digits); not used while working.
    pub text: &'a str,
}

const TEXT: u16 = rgb565(40, 44, 56);
const TRACK: u16 = rgb565(212, 210, 204);
const EDGE: u16 = rgb565(120, 126, 142);
const FILL: u16 = rgb565(26, 140, 207);
const FILL_DONE: u16 = rgb565(60, 170, 90);
const FILL_FAILED: u16 = rgb565(210, 60, 50);

/// The progress bar, under the rune.
pub const BAR: Rect = Rect::new(108, 374, 250, 22);
/// Where the count or the message is written, centered under the bar.
const TEXT_Y: i32 = 404;
/// Bar and text: send only this to the panel when the progress changes.
pub const PROGRESS_AREA: Rect = Rect::new(105, 366, 256, 60);
/// The rune: send only this to the panel when the pulse changes.
pub const PULSE_AREA: Rect = LoadingScreen::BOX;
// the two areas must not overlap (each is drawn and sent on its own)
const _: () = assert!(PULSE_AREA.y + PULSE_AREA.h <= PROGRESS_AREA.y);

pub struct TransferScreen {
    loading: LoadingScreen,
}

impl Default for TransferScreen {
    fn default() -> Self {
        Self::new()
    }
}

impl TransferScreen {
    pub fn new() -> Self {
        Self { loading: LoadingScreen::new() }
    }

    /// Draw the whole screen at the time `now_ms` (for the pulse).
    pub fn draw(&mut self, fb: &mut Framebuffer, lang: Language, view: &TransferView, now_ms: u64) {
        self.loading.draw_background(fb);
        self.loading.draw_rune(fb, now_ms);
        self.draw_progress(fb, lang, view);
    }

    /// Only the rune (the pulse), inside [`PULSE_AREA`].
    pub fn draw_pulse(&mut self, fb: &mut Framebuffer, now_ms: u64) {
        self.loading.draw_rune(fb, now_ms);
    }

    /// Only the bar and the text under it, inside [`PROGRESS_AREA`].
    pub fn draw_progress(&self, fb: &mut Framebuffer, lang: Language, v: &TransferView) {
        self.loading.draw_background_in(fb, PROGRESS_AREA);
        let share = match v.status {
            TransferStatus::Working if v.bytes_total > 0 => (u64::from(v.bytes_done.min(v.bytes_total)) * BAR.w as u64 / u64::from(v.bytes_total)) as i32,
            TransferStatus::Working => 0,
            _ => BAR.w,
        };
        let fill = match v.status {
            TransferStatus::Working => FILL,
            TransferStatus::Done => FILL_DONE,
            TransferStatus::Failed => FILL_FAILED,
        };
        fb.fill_rect(BAR.x, BAR.y, BAR.w, BAR.h, TRACK);
        fb.fill_rect(BAR.x, BAR.y, share, BAR.h, fill);
        fb.rect_outline(BAR.x - 1, BAR.y - 1, BAR.w + 2, BAR.h + 2, 1, EDGE);
        let text = match v.status {
            TransferStatus::Working => format!("{} / {}", v.files_done, v.files_total),
            TransferStatus::Done => String::from(tr(lang, Key::UsbDone)),
            TransferStatus::Failed => format!("{}: {}", tr(lang, Key::UsbFailed), v.text),
        };
        draw_text_centered(fb, CENTER_X, TEXT_Y, &text.to_uppercase(), 2, TEXT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fb::{H, W};
    use crate::text::text_width;

    fn view(status: TransferStatus, done: u32, bytes: u32, text: &str) -> TransferView<'_> {
        TransferView { status, files_done: done, files_total: 69, bytes_done: bytes, bytes_total: 1000, text }
    }

    fn inside_circle(x: i32, y: i32) -> bool {
        let (dx, dy) = (x - W as i32 / 2, y - H as i32 / 2);
        dx * dx + dy * dy < 233 * 233
    }

    #[test]
    fn the_bar_and_its_text_stay_inside_the_round_panel_and_inside_the_progress_area() {
        let widest = text_width("FEHLER: VERIFY", 2).max(text_width("ERROR: VERIFY", 2));
        let text = Rect::new(CENTER_X - widest / 2, TEXT_Y, widest, 18);
        for r in [BAR, text, PROGRESS_AREA] {
            for (x, y) in [(r.x, r.y), (r.x + r.w, r.y), (r.x, r.y + r.h), (r.x + r.w, r.y + r.h)] {
                assert!(inside_circle(x, y), "({x}, {y}) is outside the circle");
            }
        }
        for r in [BAR.inflate(1), text] {
            assert!(r.x >= PROGRESS_AREA.x && r.y >= PROGRESS_AREA.y && r.x + r.w <= PROGRESS_AREA.x + PROGRESS_AREA.w && r.y + r.h <= PROGRESS_AREA.y + PROGRESS_AREA.h, "{r:?} sticks out of the progress area");
        }
    }

    #[test]
    fn the_bar_fills_in_proportion_and_the_partial_drawings_give_the_same_pixels_as_the_whole() {
        for lang in [Language::De, Language::En] {
            let mut screen = TransferScreen::new();
            let mut parts = Framebuffer::new(false);
            screen.draw(&mut parts, lang, &view(TransferStatus::Working, 10, 0, ""), 0);
            // later: the pulse and the progress move on, each drawn by itself
            let later = view(TransferStatus::Working, 11, 500, "");
            screen.draw_pulse(&mut parts, 1200);
            screen.draw_progress(&mut parts, lang, &later);
            let mut whole = Framebuffer::new(false);
            screen.draw(&mut whole, lang, &later, 1200);
            assert!(whole.pixels() == parts.pixels(), "partial and whole drawing differ ({lang:?})");
            let y = BAR.y + BAR.h / 2;
            assert_eq!(whole.get(BAR.x + 10, y), FILL);
            assert_eq!(whole.get(BAR.x + BAR.w / 2 - 3, y), FILL);
            assert_eq!(whole.get(BAR.x + BAR.w / 2 + 3, y), TRACK);
        }
    }

    #[test]
    fn the_progress_wipes_what_was_there_before_and_leaves_the_marble() {
        let mut screen = TransferScreen::new();
        let mut a = Framebuffer::new(false);
        screen.draw(&mut a, Language::De, &view(TransferStatus::Failed, 3, 0, "VERIFY"), 0);
        screen.draw_progress(&mut a, Language::De, &view(TransferStatus::Working, 4, 100, ""));
        let mut b = Framebuffer::new(false);
        screen.draw(&mut b, Language::De, &view(TransferStatus::Working, 4, 100, ""), 0);
        assert!(a.pixels() == b.pixels(), "a long message left traces behind");
    }

    #[test]
    fn the_pulse_changes_only_the_square_around_the_rune() {
        let mut screen = TransferScreen::new();
        let (mut a, mut b) = (Framebuffer::new(false), Framebuffer::new(false));
        let v = view(TransferStatus::Working, 1, 10, "");
        screen.draw(&mut a, Language::En, &v, 0);
        screen.draw(&mut b, Language::En, &v, 1200);
        let r = PULSE_AREA;
        let mut differs = 0;
        for y in 0..H as i32 {
            for x in 0..W as i32 {
                let in_box = x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h;
                if a.get(x, y) != b.get(x, y) {
                    assert!(in_box, "({x}, {y}) changed outside the pulse area");
                    differs += 1;
                }
            }
        }
        assert!(differs > 1000, "the pulse must be visible");
    }

    #[test]
    fn done_and_failed_look_different_and_nothing_divides_by_zero() {
        let mut screen = TransferScreen::new();
        let mut draw = |v: TransferView| {
            let mut fb = Framebuffer::new(false);
            screen.draw(&mut fb, Language::De, &v, 0);
            fb.pixels().to_vec()
        };
        let empty = TransferView { status: TransferStatus::Working, files_done: 0, files_total: 0, bytes_done: 0, bytes_total: 0, text: "" };
        let working = draw(empty);
        let done = draw(TransferView { status: TransferStatus::Done, ..empty });
        let failed = draw(TransferView { status: TransferStatus::Failed, text: "write", ..empty });
        assert!(working != done && working != failed && done != failed);
    }
}
