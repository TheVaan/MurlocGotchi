//! Text with the built-in font: capitals only, drawn by scaling the 5 x 9 glyphs up.
use crate::fb::{rgb565, Framebuffer};
use murlocgotchi_assets_format::builtin_font::{glyph_rows, to_font_char, HEIGHT, WIDTH};

/// Distance from one character to the next, in glyph pixels (the glyph and one pixel of gap).
const ADVANCE: i32 = WIDTH as i32 + 1;

/// Characters to draw for `text`: capitals, and ß as two S.
fn chars_of(text: &str) -> impl Iterator<Item = char> + '_ {
    text.chars().flat_map(|c| {
        let (ch, n) = if c == 'ß' { ('S', 2) } else { (to_font_char(c), 1) };
        core::iter::repeat(ch).take(n)
    })
}

/// Width in pixels of `text` at `scale` (without the gap after the last character).
pub fn text_width(text: &str, scale: i32) -> i32 {
    let n = chars_of(text).count() as i32;
    if n == 0 {
        0
    } else {
        (n * ADVANCE - 1) * scale
    }
}

/// Height of a line at `scale`, from the top of the dots of Ä to the baseline row.
pub fn text_height(scale: i32) -> i32 {
    i32::from(HEIGHT) * scale
}

/// Draw `text` with its top-left corner at (x, y).
pub fn draw_text(fb: &mut Framebuffer, x: i32, y: i32, text: &str, scale: i32, color: u16) {
    let mut cx = x;
    for ch in chars_of(text) {
        if let Some(rows) = glyph_rows(ch) {
            for (ry, bits) in rows.iter().enumerate() {
                for rx in 0..WIDTH {
                    if bits & (0x80 >> rx) != 0 {
                        fb.fill_rect(cx + i32::from(rx) * scale, y + ry as i32 * scale, scale, scale, color);
                    }
                }
            }
        }
        cx += ADVANCE * scale;
    }
}

/// Draw `text` centered on `cx`.
pub fn draw_text_centered(fb: &mut Framebuffer, cx: i32, y: i32, text: &str, scale: i32, color: u16) {
    draw_text(fb, cx - text_width(text, scale) / 2, y, text, scale, color);
}

/// Text with a dark shadow, readable on any background.
pub fn draw_label(fb: &mut Framebuffer, cx: i32, y: i32, text: &str, scale: i32, color: u16) {
    let shadow = rgb565(20, 20, 40);
    draw_text_centered(fb, cx + scale.max(2) / 2 + 1, y + scale.max(2) / 2 + 1, text, scale, shadow);
    draw_text_centered(fb, cx, y, text, scale, color);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widths_follow_the_character_count_and_scale() {
        assert_eq!(text_width("", 3), 0);
        assert_eq!(text_width("A", 1), 5);
        assert_eq!(text_width("AB", 1), 11);
        assert_eq!(text_width("AB", 3), 33);
        assert_eq!(text_width("ß", 1), text_width("SS", 1));
        assert_eq!(text_width("abc", 2), text_width("ABC", 2));
    }

    #[test]
    fn drawing_sets_pixels_only_where_the_glyph_is() {
        let mut fb = Framebuffer::new(false);
        let white = rgb565(255, 255, 255);
        draw_text(&mut fb, 10, 20, "I", 2, white);
        // "I" has a bar on its first and last rows: row 2 (the first glyph row after the dots)
        assert_eq!(fb.get(10, 20 + 2 * 2), white);
        assert_eq!(fb.get(10 + 4 * 2, 20 + 2 * 2), white);
        // and the dot rows above are empty, as is the area left of the glyph
        assert_eq!(fb.get(10, 20), 0);
        assert_eq!(fb.get(9, 20 + 2 * 2), 0);
    }

    #[test]
    fn the_same_text_looks_the_same_with_both_byte_orders() {
        let mut a = Framebuffer::new(false);
        let mut b = Framebuffer::new(true);
        draw_text(&mut a, 5, 5, "HALLO ÄÖ!", 2, rgb565(200, 100, 50));
        draw_text(&mut b, 5, 5, "HALLO ÄÖ!", 2, rgb565(200, 100, 50));
        assert_eq!(a.to_rgb(), b.to_rgb());
    }

    #[test]
    fn text_near_the_edge_is_clipped_not_a_crash() {
        let mut fb = Framebuffer::new(false);
        draw_text(&mut fb, -20, -5, "CLIP", 4, rgb565(255, 0, 0));
        draw_text(&mut fb, 440, 460, "CLIP", 4, rgb565(255, 0, 0));
    }
}
