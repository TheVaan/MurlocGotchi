//! The question and the progress when the SD card has no usable file system (a new card, one
//! from another device): format it, or leave it. Both languages are on the screen, because nothing
//! has been chosen yet (the language comes with the first game), and no asset is used, because
//! the card with the assets is the very thing that is missing.
use crate::fb::{rgb565, Framebuffer};
use crate::layout::{Rect, CENTER_X, NOTICE_BOTTOM, NOTICE_TOP};
use crate::render::{button, danger_button};
use crate::text::{draw_label, draw_text_centered};
use alloc::format;

const BACKGROUND: u16 = rgb565(22, 26, 44);
const WHITE: u16 = rgb565(250, 250, 250);
const TRACK: u16 = rgb565(60, 66, 92);
const FILL: u16 = rgb565(26, 140, 207);
const GREEN: u16 = rgb565(90, 190, 110);
const RED: u16 = rgb565(230, 110, 100);

/// What the screen shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatState {
    /// The question, with the two buttons.
    Ask,
    /// Writing; the share done in thousandths.
    Working { permille: u16 },
    Done,
    /// The card refused a write.
    Failed,
    /// Smaller than a FAT32 volume can be.
    TooSmall,
}

/// The two answers to the question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatChoice {
    /// Leave the card as it is.
    Skip,
    Format,
}

/// The progress bar.
pub const BAR: Rect = Rect::new(83, 232, 300, 26);
/// Bar and percentage: all that changes while writing, so this is all that is sent to the panel.
pub const PROGRESS_AREA: Rect = Rect::new(73, 222, 320, 80);

/// Which answer a tap at (x, y) gives, if any. The buttons are the ones of the "newer save" notice.
pub fn choice_at(x: i32, y: i32) -> Option<FormatChoice> {
    if NOTICE_TOP.inflate(4).contains(x, y) {
        Some(FormatChoice::Skip)
    } else if NOTICE_BOTTOM.inflate(4).contains(x, y) {
        Some(FormatChoice::Format)
    } else {
        None
    }
}

/// Draw the whole screen. `card_mb` is the size of the card in MB (0 = unknown).
pub fn draw(fb: &mut Framebuffer, state: FormatState, card_mb: u32) {
    fb.clear(BACKGROUND);
    draw_label(fb, CENTER_X, 66, "SD-Karte", 3, WHITE);
    if card_mb > 0 {
        draw_text_centered(fb, CENTER_X, 98, &format!("{card_mb} MB"), 2, TRACK_TEXT);
    }
    match state {
        FormatState::Ask => {
            lines(fb, 124, ["Kein lesbares Dateisystem.", "Formatieren löscht alles.", "No readable file system.", "Formatting erases it all."]);
            button(fb, NOTICE_TOP, "Überspringen / Skip", 2);
            danger_button(fb, NOTICE_BOTTOM, "Formatieren / Format", 2);
        }
        FormatState::Working { permille } => {
            lines(fb, 124, ["Formatiere ...", "Bitte nicht ausschalten.", "Formatting ...", "Please do not switch off."]);
            draw_progress(fb, permille);
        }
        FormatState::Done => {
            lines(fb, 124, ["Fertig!", "Jetzt Dateien per USB kopieren.", "Done!", "Now copy the files over USB."]);
            draw_bar(fb, 1000, GREEN);
        }
        FormatState::Failed => {
            lines(fb, 124, ["Formatieren fehlgeschlagen.", "Karte prüfen oder tauschen.", "Formatting failed.", "Check or replace the card."]);
            draw_bar(fb, 1000, RED);
        }
        FormatState::TooSmall => {
            lines(fb, 124, ["Die Karte ist zu klein.", "Mindestens 64 MB nötig.", "The card is too small.", "At least 64 MB needed."]);
            draw_bar(fb, 1000, RED);
        }
    }
}

const TRACK_TEXT: u16 = rgb565(170, 178, 205);

/// Two lines in German, then two in English.
fn lines(fb: &mut Framebuffer, y: i32, text: [&str; 4]) {
    for (i, line) in text.iter().enumerate() {
        let gap = if i >= 2 { 8 } else { 0 };
        draw_label(fb, CENTER_X, y + i as i32 * 22 + gap, line, 2, WHITE);
    }
}

fn draw_bar(fb: &mut Framebuffer, permille: u16, color: u16) {
    fb.fill_rect(BAR.x, BAR.y, BAR.w, BAR.h, TRACK);
    fb.fill_rect(BAR.x, BAR.y, BAR.w * i32::from(permille.min(1000)) / 1000, BAR.h, color);
}

/// Draw only the bar and the percentage (inside [`PROGRESS_AREA`]), while writing.
pub fn draw_progress(fb: &mut Framebuffer, permille: u16) {
    let a = PROGRESS_AREA;
    fb.fill_rect(a.x, a.y, a.w, a.h, BACKGROUND);
    draw_bar(fb, permille, FILL);
    draw_text_centered(fb, CENTER_X, BAR.y + BAR.h + 14, &format!("{} %", permille.min(1000) / 10), 2, WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fb::{H, W};

    #[test]
    fn the_buttons_are_the_ones_of_the_other_notice_and_far_apart() {
        let top = (NOTICE_TOP.x + NOTICE_TOP.w / 2, NOTICE_TOP.y + NOTICE_TOP.h / 2);
        let bottom = (NOTICE_BOTTOM.x + NOTICE_BOTTOM.w / 2, NOTICE_BOTTOM.y + NOTICE_BOTTOM.h / 2);
        assert_eq!(choice_at(top.0, top.1), Some(FormatChoice::Skip));
        assert_eq!(choice_at(bottom.0, bottom.1), Some(FormatChoice::Format));
        assert_eq!(choice_at(20, 230), None);
        assert_eq!(choice_at(233, 300), None, "the gap between the buttons does nothing");
    }

    #[test]
    fn the_progress_area_holds_the_bar_and_the_percentage_and_nothing_else_changes() {
        let a = PROGRESS_AREA;
        assert!(a.x <= BAR.x && a.y <= BAR.y && a.x + a.w >= BAR.x + BAR.w && a.y + a.h >= BAR.y + BAR.h + 40);
        // drawing the progress at two values changes pixels inside the area only
        let mut one = Framebuffer::new(false);
        draw(&mut one, FormatState::Working { permille: 0 }, 7580);
        let mut two = Framebuffer::new(false);
        draw(&mut two, FormatState::Working { permille: 0 }, 7580);
        draw_progress(&mut two, 640);
        let mut full = Framebuffer::new(false);
        draw(&mut full, FormatState::Working { permille: 640 }, 7580);
        assert_eq!(two.to_rgb(), full.to_rgb(), "the partial drawing equals the full one");
        for y in 0..H as i32 {
            for x in 0..W as i32 {
                if !a.contains(x, y) {
                    assert_eq!(one.get(x, y), two.get(x, y), "({x}, {y}) is outside the progress area");
                }
            }
        }
    }

    #[test]
    fn the_four_lines_end_above_the_buttons_and_the_bar() {
        // 124 + 3 * 22 + 8 + 18 (the height of a line of scale 2)
        const LAST_LINE_END: i32 = 124 + 3 * 22 + 8 + 18;
        const { assert!(LAST_LINE_END < NOTICE_TOP.y && LAST_LINE_END < BAR.y && LAST_LINE_END < PROGRESS_AREA.y) };
    }

    #[test]
    fn every_state_draws_without_trouble() {
        for state in [FormatState::Ask, FormatState::Working { permille: 500 }, FormatState::Done, FormatState::Failed, FormatState::TooSmall] {
            for mb in [0, 7580] {
                let mut fb = Framebuffer::new(false);
                draw(&mut fb, state, mb);
            }
        }
    }
}
