//! A test font in the `.mgf` version 2 format (proportional, anti-aliased), made from the hand drawn
//! 5 x 7 capitals of the built-in font by scaling them up with area coverage. It stands in for a
//! font made from a TrueType file in tests and in the simulator, so nothing of a game font is ever
//! needed in the repository. It is not part of [`crate::generate_all`]: a card with these files
//! would draw all text with it instead of the built-in font.
//!
//! The shapes are the capitals of the built-in font; lowercase letters are the same shapes a
//! little smaller (so the text has two cases and descenders like a real font), `ß` is a `B`. The
//! advance of a glyph follows its width (narrow for `.`, `I` is as wide as any capital, because the
//! built-in `I` has serifs), so texts are proportional. The widths are about those of a real serif font.
use murlocgotchi_assets_format::builtin_font;
use murlocgotchi_assets_format::font2::{self, Encoding, GlyphInput};

/// The sizes of the files, like the importer's (`font/f16.mgf` to `font/f48.mgf`).
pub const SIZES: [u8; 4] = [16, 24, 32, 48];

/// Lowercase letters are this much smaller than the capitals.
const SMALL: f32 = 0.78;

/// Where a glyph file lives on the card.
pub fn path(size: u8) -> String {
    format!("font/f{size}.mgf")
}

/// One of the four files as bytes.
pub fn font_file(size: u8) -> Vec<u8> {
    let fs = f32::from(size) / 10.0; // pixels per cell of the 5 x 7 drawing
    let base = (9.0 * fs).ceil() as usize; // the baseline row
    let drop = (2.0 * fs * SMALL).ceil() as usize + 1; // room below the baseline for g, j, p, q, y
    // (character, advance, bearing x, bearing y, width, height, alpha) of each glyph
    type Made = (char, u8, i8, i8, u8, u8, Vec<u8>);
    let mut owned: Vec<Made> = Vec::new();
    for c in chars() {
        let (rows, scale) = shape(c);
        let rows = rows.expect("listed characters have a shape");
        let s = fs * scale;
        let descends = "gjpqy".contains(c);
        let cols = (0..5).rev().find(|&x| rows.iter().any(|r| r & (0x80 >> x) != 0));
        let advance = match cols {
            Some(last) => ((last as f32 + 2.0) * s).round() as u8,
            None => (3.0 * fs).round() as u8, // the space
        };
        // draw into a canvas that spans the whole glyph box, then cut it to the ink
        let (w, h) = ((5.0 * s).ceil() as usize + 1, base + drop);
        let mut alpha = vec![0u8; w * h];
        let y0 = base as f32 - 9.0 * s + if descends { 2.0 * s } else { 0.0 }; // top of the 9 cell rows
        for (cy, bits) in rows.iter().enumerate() {
            for cx in 0..5 {
                if bits & (0x80 >> cx) == 0 {
                    continue;
                }
                let (left, top) = (cx as f32 * s, y0 + cy as f32 * s);
                for py in (top.floor().max(0.0) as usize)..((top + s).ceil() as usize).min(h) {
                    for px in (left.floor() as usize)..((left + s).ceil() as usize).min(w) {
                        let ox = ((px as f32 + 1.0).min(left + s) - (px as f32).max(left)).max(0.0);
                        let oy = ((py as f32 + 1.0).min(top + s) - (py as f32).max(top)).max(0.0);
                        let a = &mut alpha[py * w + px];
                        *a = (*a).saturating_add((ox * oy * 255.0).round() as u8);
                    }
                }
            }
        }
        let ink: Vec<(usize, usize)> = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|&(x, y)| alpha[y * w + x] != 0).collect();
        if ink.is_empty() {
            owned.push((c, advance, 0, 0, 0, 0, Vec::new()));
            continue;
        }
        let (x0, x1) = (ink.iter().map(|p| p.0).min().unwrap(), ink.iter().map(|p| p.0).max().unwrap());
        let (y0r, y1) = (ink.iter().map(|p| p.1).min().unwrap(), ink.iter().map(|p| p.1).max().unwrap());
        let (cw, ch) = (x1 - x0 + 1, y1 - y0r + 1);
        let mut cut = Vec::with_capacity(cw * ch);
        for y in y0r..=y1 {
            cut.extend_from_slice(&alpha[y * w + x0..y * w + x0 + cw]);
        }
        owned.push((c, advance, x0 as i8, (base - y0r) as i8, cw as u8, ch as u8, cut));
    }
    let glyphs: Vec<GlyphInput> = owned.iter().map(|(c, adv, bx, by, w, h, a)| GlyphInput { ch: *c, advance: *adv, bearing_x: *bx, bearing_y: *by, width: *w, height: *h, alpha: a }).collect();
    let ascent = base as u8 + 1;
    let line = ascent + drop as u8 + 1;
    font2::encode(size, line, ascent, Encoding::Rle, &glyphs).expect("the test font is valid")
}

/// All four files as `(path, bytes)`.
pub fn font_files() -> Vec<(String, Vec<u8>)> {
    SIZES.iter().map(|&s| (path(s), font_file(s))).collect()
}

/// Every character of the test font: the letters in both cases, the digits, the signs of the
/// built-in font, the umlauts and `ß`.
fn chars() -> Vec<char> {
    let mut v: Vec<char> = builtin_font::chars().collect();
    v.extend('a'..='z');
    v.extend("äöüß".chars());
    v
}

/// The nine rows of the shape of `c` and its size relative to a capital.
fn shape(c: char) -> (Option<[u8; 9]>, f32) {
    match c {
        'ß' => (builtin_font::glyph_rows('B'), 1.0),
        'ä' | 'ö' | 'ü' => (builtin_font::glyph_rows(c.to_uppercase().next().unwrap()), SMALL),
        c if c.is_ascii_lowercase() => (builtin_font::glyph_rows(c.to_ascii_uppercase()), SMALL),
        c => (builtin_font::glyph_rows(c), 1.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use murlocgotchi_assets_format::font2::Font2;

    #[test]
    fn the_four_files_parse_and_hold_both_cases_the_umlauts_and_the_signs() {
        for (p, bytes) in font_files() {
            let f = Font2::parse(&bytes).unwrap_or_else(|e| panic!("{p}: {e:?}"));
            assert_eq!(p, format!("font/f{}.mgf", f.size()));
            for c in "AZaz09ÄÖÜäöüß .,:;!?'-+=/%()<>*_".chars() {
                assert!(f.glyph(c).is_some(), "{p} lacks {c}");
            }
            assert!(bytes.len() < 60_000, "{p} is {} bytes", bytes.len());
        }
    }

    #[test]
    fn the_glyphs_are_proportional_anti_aliased_and_grow_with_the_size() {
        let small = font_file(16);
        let big = font_file(48);
        let (s, b) = (Font2::parse(&small).unwrap(), Font2::parse(&big).unwrap());
        assert!(s.advance('.') < s.advance('M') && s.advance('i') < s.advance('M'), "narrow signs are narrower");
        assert!(s.advance('a') < s.advance('A'), "lowercase is smaller");
        assert!(b.text_width("Hallo") > 2 * s.text_width("Hallo"));
        // a soft edge: some pixel that is neither clear nor solid
        let g = b.glyph('O').unwrap();
        let mut buf = vec![0u8; g.pixels()];
        g.decode(&mut buf).unwrap();
        assert!(buf.iter().any(|&a| a > 0 && a < 255) && buf.contains(&255));
        // the baseline: a capital rests on it, a descender hangs below it
        assert_eq!(i32::from(b.glyph('H').unwrap().bearing_y) - i32::from(b.glyph('H').unwrap().height), 0);
        assert!(i32::from(b.glyph('g').unwrap().bearing_y) - i32::from(b.glyph('g').unwrap().height) < 0);
        assert!(b.glyph('Ä').unwrap().bearing_y > b.glyph('A').unwrap().bearing_y, "the dots stand above the capital");
    }
}
