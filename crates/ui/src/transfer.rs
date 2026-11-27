//! The screen while asset files are copied to the SD card over USB.
use crate::fb::{rgb565, Framebuffer};
use crate::i18n::{tr, Key};
use crate::layout::{Rect, CENTER_X};
use crate::text::draw_label;
use alloc::format;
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
    /// The file being written (or the reason, when it failed): short, letters and digits.
    pub text: &'a str,
}

const BACKGROUND: u16 = rgb565(14, 18, 34);
const WHITE: u16 = rgb565(250, 250, 250);
const MUTED: u16 = rgb565(160, 170, 200);

/// The progress bar and its surroundings; what changes while a file is written.
pub const BAR: Rect = Rect::new(83, 232, 300, 26);
/// The part of the screen that changes while data arrives (bar, count and file name): send only
/// this to the panel between two files.
pub const PROGRESS_AREA: Rect = Rect::new(70, 220, 326, 130);

/// Draw the whole screen.
pub fn draw_transfer(fb: &mut Framebuffer, lang: Language, v: &TransferView) {
    fb.clear(BACKGROUND);
    let (title, color) = match v.status {
        TransferStatus::Working => (tr(lang, Key::UsbTitle), WHITE),
        TransferStatus::Done => (tr(lang, Key::UsbDone), rgb565(110, 220, 120)),
        TransferStatus::Failed => (tr(lang, Key::UsbFailed), rgb565(240, 100, 90)),
    };
    draw_label(fb, CENTER_X, 120, title, 3, color);
    draw_progress(fb, v);
    match v.status {
        TransferStatus::Working => draw_label(fb, CENTER_X, 372, tr(lang, Key::UsbKeepPlugged), 2, MUTED),
        TransferStatus::Done => draw_label(fb, CENTER_X, 372, tr(lang, Key::UsbRestarting), 2, MUTED),
        TransferStatus::Failed => {}
    }
}

/// Draw only the progress part (bar, count, file name): the same pixels as in [`draw_transfer`].
pub fn draw_progress(fb: &mut Framebuffer, v: &TransferView) {
    fb.fill_rect(PROGRESS_AREA.x, PROGRESS_AREA.y, PROGRESS_AREA.w, PROGRESS_AREA.h, BACKGROUND);
    if v.status == TransferStatus::Failed {
        draw_label(fb, CENTER_X, 270, v.text, 2, WHITE);
        return;
    }
    let share = if v.bytes_total == 0 { 0 } else { (u64::from(v.bytes_done.min(v.bytes_total)) * u64::from(BAR.w as u32) / u64::from(v.bytes_total)) as i32 };
    fb.fill_rect(BAR.x, BAR.y, BAR.w, BAR.h, rgb565(34, 40, 66));
    fb.fill_rect(BAR.x, BAR.y, share, BAR.h, rgb565(58, 167, 232));
    fb.rect_outline(BAR.x - 1, BAR.y - 1, BAR.w + 2, BAR.h + 2, 1, rgb565(120, 140, 205));
    let count = format!("{} / {}", v.files_done, v.files_total);
    draw_label(fb, CENTER_X, 280, &count, 3, WHITE);
    draw_label(fb, CENTER_X, 322, v.text, 2, MUTED);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fb::{H, W};

    fn view(status: TransferStatus, done: u32, bytes: u32, text: &str) -> TransferView<'_> {
        TransferView { status, files_done: done, files_total: 69, bytes_done: bytes, bytes_total: 1000, text }
    }

    #[test]
    fn the_progress_parts_stay_inside_the_round_panel() {
        let c = (W as i32 / 2, H as i32 / 2);
        for r in [BAR, PROGRESS_AREA] {
            for (x, y) in [(r.x, r.y), (r.x + r.w, r.y), (r.x, r.y + r.h), (r.x + r.w, r.y + r.h)] {
                let (dx, dy) = (x - c.0, y - c.1);
                assert!(dx * dx + dy * dy < 233 * 233, "({x}, {y}) is outside the circle");
            }
        }
    }

    #[test]
    fn the_bar_fills_in_proportion_and_the_partial_drawing_gives_the_same_pixels() {
        for lang in [Language::De, Language::En] {
            let mut full = Framebuffer::new(false);
            draw_transfer(&mut full, lang, &view(TransferStatus::Working, 10, 0, "bg/a0d.mgi"));
            let mut part = Framebuffer::new(false);
            draw_transfer(&mut part, lang, &view(TransferStatus::Working, 10, 0, "bg/a0d.mgi"));
            // advance only the progress part, then draw the same state completely
            let later = view(TransferStatus::Working, 11, 500, "spr/egg.mgi");
            draw_progress(&mut part, &later);
            draw_transfer(&mut full, lang, &later);
            assert!(full.pixels() == part.pixels(), "partial and full drawing differ ({lang:?})");
            // half the bar is filled
            let y = BAR.y + BAR.h / 2;
            assert_eq!(full.get(BAR.x + 10, y), rgb565(58, 167, 232));
            assert_eq!(full.get(BAR.x + BAR.w / 2 - 3, y), rgb565(58, 167, 232));
            assert_eq!(full.get(BAR.x + BAR.w / 2 + 3, y), rgb565(34, 40, 66));
        }
    }

    #[test]
    fn done_and_failed_look_different_and_nothing_divides_by_zero() {
        let draw = |v: TransferView| {
            let mut fb = Framebuffer::new(false);
            draw_transfer(&mut fb, Language::De, &v);
            fb.pixels().to_vec()
        };
        let empty = TransferView { status: TransferStatus::Working, files_done: 0, files_total: 0, bytes_done: 0, bytes_total: 0, text: "" };
        let working = draw(empty);
        let done = draw(TransferView { status: TransferStatus::Done, ..empty });
        let failed = draw(TransferView { status: TransferStatus::Failed, text: "sd write", ..empty });
        assert!(working != done && working != failed && done != failed);
    }
}
