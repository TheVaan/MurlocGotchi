use super::*;
use crate::font2::{encode, Encoding, GlyphInput};

const WHITE: u16 = 0xFFFF;
const RED: u16 = 0xF800;
const BG: u16 = 0x001F; // blue

/// A font with the given glyphs (`ch`, width, height, alpha bytes), advance = width + 1.
fn font_bytes(encoding: Encoding, glyphs: &[(char, u8, u8, &[u8])]) -> Vec<u8> {
    let list: Vec<GlyphInput> = glyphs
        .iter()
        .map(|&(ch, w, h, alpha)| GlyphInput { ch, advance: w + 1, bearing_x: 0, bearing_y: h as i8, width: w, height: h, alpha })
        .collect();
    encode(8, 10, 8, encoding, &list).unwrap()
}

/// A 3 x 2 glyph: rows `255 128 0` and `0 255 1`.
const MIXED: [u8; 6] = [255, 128, 0, 0, 255, 1];

fn draw_at(encoding: Encoding, w: usize, h: usize, x: i32, y: i32) -> Vec<u16> {
    let bytes = font_bytes(encoding, &[('m', 3, 2, &MIXED)]);
    let font = Font2::parse(&bytes).unwrap();
    let mut dst = vec![BG; w * h];
    blend_glyph(&mut dst, w, h, x, y, &font.glyph('m').unwrap(), RED);
    dst
}

#[test]
fn blending_is_exact_at_the_ends_and_in_the_middle() {
    assert_eq!(blend565(BG, RED, 0), BG);
    assert_eq!(blend565(BG, RED, 255), RED);
    // half way from black to white: every field about half
    let half = blend565(0, WHITE, 128);
    assert_eq!(((half >> 11) & 31, (half >> 5) & 63, half & 31), (16, 32, 16));
    // the same rounding as hw-drivers::sprite::blend565: (s * a + d * (255 - a) + 127) / 255
    assert_eq!(blend565(0x001F, 0xF800, 64) >> 11, (31 * 64 + 127) / 255);
}

#[test]
fn alpha_decides_how_much_color_lands_on_the_ground() {
    for encoding in [Encoding::Raw, Encoding::Rle] {
        let dst = draw_at(encoding, 5, 4, 1, 1);
        let at = |x: usize, y: usize| dst[y * 5 + x];
        assert_eq!(at(1, 1), RED, "alpha 255");
        assert_eq!(at(3, 1), BG, "alpha 0 leaves the ground");
        assert_eq!(at(1, 2), BG);
        assert_eq!(at(2, 2), RED);
        // alpha 128: between blue and red, in both fields
        let mid = at(2, 1);
        assert_ne!(mid, BG);
        assert_ne!(mid, RED);
        assert_eq!((mid >> 11) & 31, (31 * 128 + 127) / 255);
        assert_eq!(mid & 31, (31 * 127 + 127) / 255);
        // alpha 1 is so weak that the 5-bit fields round back to the ground
        assert_eq!(at(3, 2), BG);
        // outside the glyph the buffer is untouched
        let touched = dst.iter().filter(|&&p| p != BG).count();
        assert_eq!(touched, 3);
    }
}

#[test]
fn a_glyph_is_clipped_at_all_four_edges() {
    // the glyph is 3 x 2 at (x, y); the buffer 4 x 3
    let (w, h) = (4usize, 3usize);
    let full = draw_at(Encoding::Rle, w, h, 0, 0);
    assert_eq!(full[0], RED);
    // left: x = -1 cuts the first column, the second column lands at 0
    let d = draw_at(Encoding::Rle, w, h, -1, 0);
    assert_eq!(d[0] >> 11, (31 * 128 + 127) / 255);
    assert_eq!(d[w], RED);
    // top: y = -1 cuts the first row; the second row (0 255 1) lands in row 0
    let d = draw_at(Encoding::Rle, w, h, 0, -1);
    assert_eq!(d[0], BG);
    assert_eq!(d[1], RED);
    // right: x = 2 leaves two columns (of three)
    let d = draw_at(Encoding::Rle, w, h, 2, 0);
    assert_eq!(d[2], RED);
    assert_eq!(d[3] >> 11, (31 * 128 + 127) / 255);
    assert_eq!(d[w + 3], RED, "second row, second column");
    // the cut column does not wrap round to the other side
    assert_eq!(d[0], BG);
    assert_eq!(d[w], BG);
    // bottom: y = 2 leaves one row (of two)
    let d = draw_at(Encoding::Rle, w, h, 0, 2);
    assert_eq!(d[2 * w], RED);
    assert_eq!(d.iter().filter(|&&p| p != BG).count(), 2, "the first row (255 128 0) is left");
}

#[test]
fn a_glyph_wholly_outside_or_an_empty_one_changes_nothing() {
    let (w, h) = (4usize, 3usize);
    let blank = vec![BG; w * h];
    for (x, y) in [(-3, 0), (0, -2), (4, 0), (0, 3), (-100, -100), (1000, 1000), (i32::MIN, 0), (i32::MAX, 0), (0, i32::MAX)] {
        assert_eq!(draw_at(Encoding::Rle, w, h, x, y), blank, "at {x}, {y}");
    }
    let bytes = font_bytes(Encoding::Raw, &[(' ', 0, 0, &[])]);
    let font = Font2::parse(&bytes).unwrap();
    let mut dst = blank.clone();
    blend_glyph(&mut dst, w, h, 0, 0, &font.glyph(' ').unwrap(), RED);
    assert_eq!(dst, blank);
    // a buffer that is smaller than it claims does not panic
    let bytes = font_bytes(Encoding::Raw, &[('m', 3, 2, &MIXED)]);
    let font = Font2::parse(&bytes).unwrap();
    let mut short = vec![BG; 3];
    blend_glyph(&mut short, 4, 3, 0, 0, &font.glyph('m').unwrap(), RED);
}

#[test]
fn raw_and_run_length_files_draw_the_same() {
    let mut alpha = Vec::new();
    for i in 0..(20 * 17) {
        alpha.push(match i % 7 {
            0 | 1 => 0,
            2 => 255,
            _ => (i * 13 % 250) as u8,
        });
    }
    let a = font_bytes(Encoding::Raw, &[('g', 20, 17, &alpha)]);
    let b = font_bytes(Encoding::Rle, &[('g', 20, 17, &alpha)]);
    let (fa, fb) = (Font2::parse(&a).unwrap(), Font2::parse(&b).unwrap());
    let (mut da, mut db) = (vec![BG; 24 * 20], vec![BG; 24 * 20]);
    blend_glyph(&mut da, 24, 20, 2, 1, &fa.glyph('g').unwrap(), WHITE);
    blend_glyph(&mut db, 24, 20, 2, 1, &fb.glyph('g').unwrap(), WHITE);
    assert_eq!(da, db);
}

#[test]
fn text_is_placed_by_pen_baseline_and_bearings() {
    // 'a': 2 x 2 solid with bearing y 2 (sits on the baseline), advance 3; font ascent 8
    let bytes = font_bytes(Encoding::Rle, &[('a', 2, 2, &[255, 255, 255, 255]), (' ', 0, 0, &[]), ('?', 1, 1, &[255])]);
    let font = Font2::parse(&bytes).unwrap();
    let (w, h) = (16usize, 12usize);
    let mut dst = vec![BG; w * h];
    let end = draw_text(&mut dst, w, h, 1, 0, &font, "a a", RED);
    assert_eq!(end, 1 + 3 + 1 + 3, "pen after text = sum of the advances (the space has width 0 + 1)");
    // baseline row 8, so the glyph covers rows 6 and 7
    let at = |x: usize, y: usize| dst[y * w + x];
    assert_eq!((at(1, 6), at(2, 7), at(3, 6)), (RED, RED, BG));
    assert_eq!(at(1, 5), BG);
    assert_eq!(at(1, 8), BG);
    assert_eq!((at(5, 6), at(6, 7)), (RED, RED), "the second 'a' after the space");
    // a character the font lacks is drawn as the fallback '?'
    let mut dst = vec![BG; w * h];
    let end = draw_text(&mut dst, w, h, 0, 0, &font, "z", RED);
    assert_eq!(end, 2);
    assert_eq!(dst[7 * w], RED, "1 x 1 fallback with bearing y 1 on row 7");
}
