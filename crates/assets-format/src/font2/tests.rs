use super::*;

/// Alpha for a w x h glyph: clear border, a solid core, soft edge and some noise, so a bitmap
/// holds every kind of run (including ones over 64 and over 128 pixels).
fn bitmap(w: u8, h: u8, seed: u32) -> Vec<u8> {
    let mut v = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let edge = x.min(w - 1 - x).min(y).min(h - 1 - y);
            v.push(match edge {
                0 => 0,
                1 => (40 + (seed + u32::from(x) * 37 + u32::from(y) * 11) % 180) as u8,
                _ => 255,
            });
        }
    }
    v
}

struct Owned {
    ch: char,
    advance: u8,
    bx: i8,
    by: i8,
    w: u8,
    h: u8,
    alpha: Vec<u8>,
}

fn owned(ch: char, advance: u8, w: u8, h: u8, seed: u32) -> Owned {
    Owned { ch, advance, bx: 1, by: if ch == ',' { -2 } else { h as i8 - 2 }, w, h, alpha: if w == 0 { vec![] } else { bitmap(w, h, seed) } }
}

fn inputs(list: &[Owned]) -> Vec<GlyphInput<'_>> {
    list.iter().map(|g| GlyphInput { ch: g.ch, advance: g.advance, bearing_x: g.bx, bearing_y: g.by, width: g.w, height: g.h, alpha: &g.alpha }).collect()
}

fn sample() -> Vec<Owned> {
    vec![
        owned('b', 11, 9, 14, 1),
        owned(' ', 6, 0, 0, 0),
        owned('?', 10, 8, 14, 2),
        owned('Ä', 14, 13, 17, 3),
        owned('H', 15, 12, 13, 4),
        owned(',', 5, 4, 5, 5),
        owned('€', 13, 30, 12, 6),
        owned('\u{10FFFF}', 7, 3, 3, 7),
    ]
}

fn made(encoding: Encoding) -> Vec<u8> {
    let list = sample();
    encode(16, 19, 14, encoding, &inputs(&list)).unwrap()
}

#[test]
fn both_encodings_round_trip() {
    for encoding in [Encoding::Raw, Encoding::Rle] {
        let bytes = made(encoding);
        let font = Font2::parse(&bytes).unwrap();
        assert_eq!((font.size(), font.line_height(), font.ascent(), font.len(), font.encoding()), (16, 19, 14, 8, encoding));
        for want in sample() {
            let g = font.glyph(want.ch).unwrap_or_else(|| panic!("{:?} is missing", want.ch));
            assert_eq!((g.ch, g.advance, g.bearing_x, g.bearing_y, g.width, g.height), (want.ch, want.advance, want.bx, want.by, want.w, want.h));
            let mut out = vec![7u8; want.alpha.len() + 3];
            g.decode(&mut out).unwrap();
            assert_eq!(&out[..want.alpha.len()], &want.alpha[..], "{:?} as {encoding:?}", want.ch);
            // the visit of the pixels sees exactly the non-zero ones, in reading order
            let mut seen = Vec::new();
            g.for_each_pixel(|x, y, a| seen.push((usize::from(y) * usize::from(want.w) + usize::from(x), a)));
            let expect: Vec<(usize, u8)> = want.alpha.iter().copied().enumerate().filter(|&(_, a)| a != 0).collect();
            assert_eq!(seen, expect);
        }
    }
}

#[test]
fn raw_rows_come_straight_from_the_file() {
    let bytes = made(Encoding::Raw);
    let font = Font2::parse(&bytes).unwrap();
    let h = font.glyph('H').unwrap();
    let want = bitmap(12, 13, 4);
    assert_eq!(h.raw_row(0), Some(&want[..12]));
    assert_eq!(h.raw_row(12), Some(&want[12 * 12..]));
    assert_eq!(h.raw_row(13), None);
    assert_eq!(font.glyph(' ').unwrap().raw_row(0), None);
    // a run-length file has no rows to hand out
    let rle = made(Encoding::Rle);
    assert_eq!(Font2::parse(&rle).unwrap().glyph('H').unwrap().raw_row(0), None);
}

#[test]
fn run_length_makes_a_solid_glyph_small() {
    let (raw, rle) = (made(Encoding::Raw), made(Encoding::Rle));
    assert!(rle.len() < raw.len(), "{} against {}", rle.len(), raw.len());
    // 100 x 1 pixels of 255: two tokens (64 + 36) instead of 100 bytes
    let solid = vec![255u8; 100];
    let g = [GlyphInput { ch: 'x', advance: 1, bearing_x: 0, bearing_y: 0, width: 100, height: 1, alpha: &solid }];
    let bytes = encode(8, 8, 6, Encoding::Rle, &g).unwrap();
    assert_eq!(bytes.len(), HEADER_LEN + ENTRY_LEN + 2);
    let mut out = [0u8; 100];
    Font2::parse(&bytes).unwrap().glyph('x').unwrap().decode(&mut out).unwrap();
    assert_eq!(out[..], solid[..]);
}

#[test]
fn the_table_is_sorted_whatever_the_input_order() {
    let bytes = made(Encoding::Rle);
    let font = Font2::parse(&bytes).unwrap();
    let codes: Vec<char> = font.iter().map(|g| g.ch).collect();
    let mut sorted = codes.clone();
    sorted.sort();
    assert_eq!(codes, sorted);
    assert_eq!(codes, [' ', ',', '?', 'H', 'b', 'Ä', '€', '\u{10FFFF}']);
}

#[test]
fn glyphs_at_the_edges_of_the_table_are_found() {
    let bytes = made(Encoding::Rle);
    let font = Font2::parse(&bytes).unwrap();
    assert_eq!(font.glyph(' ').map(|g| g.advance), Some(6), "first");
    assert_eq!(font.glyph('\u{10FFFF}').map(|g| g.advance), Some(7), "last");
    assert!(font.glyph('\u{1F}').is_none(), "before the first");
    assert!(font.glyph('!').is_none(), "between two");
    assert!(font.glyph('\u{10FFFE}').is_none(), "just before the last");
    // a one-glyph font and an empty one
    let one = [owned('a', 5, 4, 4, 9)];
    let bytes = encode(8, 9, 7, Encoding::Raw, &inputs(&one)).unwrap();
    let f = Font2::parse(&bytes).unwrap();
    assert!(f.glyph('a').is_some() && f.glyph('b').is_none() && f.glyph('`').is_none());
    let bytes = encode(8, 9, 7, Encoding::Rle, &[]).unwrap();
    let f = Font2::parse(&bytes).unwrap();
    assert!(f.is_empty() && f.glyph('a').is_none() && f.glyph_or_fallback('a').is_none());
}

#[test]
fn text_width_is_the_sum_of_the_advances_and_the_fallback_fills_gaps() {
    let bytes = made(Encoding::Rle);
    let font = Font2::parse(&bytes).unwrap();
    assert_eq!(font.text_width(""), 0);
    assert_eq!(font.text_width("Hb, H"), 15 + 11 + 5 + 6 + 15);
    // 'q' and a newline are not in the font: they take the width of '?'
    assert_eq!(font.advance('q'), 10);
    assert_eq!(font.text_width("Hq\n"), 15 + 10 + 10);
    assert_eq!(font.glyph_or_fallback('q').map(|g| g.ch), Some('?'));
    assert_eq!(font.glyph_or_fallback('H').map(|g| g.ch), Some('H'));
    // a font without '?' has nothing to fall back on: half the size
    let one = [owned('a', 5, 4, 4, 9)];
    let bytes = encode(16, 19, 14, Encoding::Raw, &inputs(&one)).unwrap();
    let f = Font2::parse(&bytes).unwrap();
    assert_eq!((f.advance('z'), f.text_width("az")), (8, 13));
}

#[test]
fn the_encoder_refuses_bad_input() {
    let list = sample();
    let g = inputs(&list);
    assert!(encode(0, 19, 14, Encoding::Raw, &g).is_err());
    assert!(encode(16, 0, 14, Encoding::Raw, &g).is_err());
    let short = [GlyphInput { ch: 'a', advance: 1, bearing_x: 0, bearing_y: 0, width: 2, height: 2, alpha: &[1, 2, 3] }];
    assert_eq!(encode(8, 8, 6, Encoding::Raw, &short).err(), Some(FormatError::BadData));
    let half_empty = [GlyphInput { ch: 'a', advance: 1, bearing_x: 0, bearing_y: 0, width: 0, height: 2, alpha: &[] }];
    assert_eq!(encode(8, 8, 6, Encoding::Raw, &half_empty).err(), Some(FormatError::BadHeader));
    let dup = [owned('a', 5, 2, 2, 1), owned('a', 6, 2, 2, 2)];
    assert_eq!(encode(8, 8, 6, Encoding::Raw, &inputs(&dup)).err(), Some(FormatError::BadData));
}

#[test]
fn damaged_and_truncated_files_are_refused() {
    for encoding in [Encoding::Raw, Encoding::Rle] {
        let good = made(encoding);
        assert!(Font2::parse(&good).is_ok());
        // every shorter file
        for len in 0..good.len() {
            assert!(Font2::parse(&good[..len]).is_err(), "{len} bytes as {encoding:?}");
        }
        assert_eq!(Font2::parse(&good[..4]).err(), Some(FormatError::TooShort));
        assert_eq!(Font2::parse(&good[..good.len() - 1]).err(), Some(FormatError::TooShort));
        let patched = |f: &dyn Fn(&mut Vec<u8>)| {
            let mut b = good.clone();
            f(&mut b);
            Font2::parse(&b).err()
        };
        assert_eq!(patched(&|b| b[0] = 0), Some(FormatError::BadMagic));
        assert_eq!(patched(&|b| b[4] = 1), Some(FormatError::UnsupportedVersion(1)));
        assert_eq!(patched(&|b| b[4] = 3), Some(FormatError::UnsupportedVersion(3)));
        assert_eq!(patched(&|b| b[5] = 0), Some(FormatError::BadHeader), "size 0");
        assert_eq!(patched(&|b| b[6] = 0), Some(FormatError::BadHeader), "line height 0");
        assert_eq!(patched(&|b| b[10] = 2), Some(FormatError::BadHeader), "unknown encoding");
        assert_eq!(patched(&|b| b[11] = 1), Some(FormatError::BadHeader), "reserved");
        assert_eq!(patched(&|b| b.push(0)), Some(FormatError::BadData), "trailing byte");
        // a glyph count that announces more table than the file has
        assert_eq!(patched(&|b| b[8] = 200), Some(FormatError::TooShort));
        // the second code point as small as the first: not strictly ascending
        let second = HEADER_LEN + ENTRY_LEN;
        assert_eq!(patched(&|b| b[second..second + 4].copy_from_slice(&u32::from(' ').to_le_bytes())), Some(FormatError::BadData));
        // out of order
        assert_eq!(patched(&|b| b[second..second + 4].copy_from_slice(&0u32.to_le_bytes())), Some(FormatError::BadData));
        // a code point that is no character (a surrogate), still in order
        assert_eq!(patched(&|b| b[HEADER_LEN..HEADER_LEN + 4].copy_from_slice(&0xD800u32.to_le_bytes())), Some(FormatError::BadData));
        // an offset beyond the bitmap area, and one that leaves a gap after the glyph before it
        assert_eq!(patched(&|b| b[second + 10] = 0xFF), Some(FormatError::BadOffset));
        assert_eq!(patched(&|b| b[second + 9] = 1), Some(FormatError::BadData));
        // a glyph with a width but no height
        assert_eq!(patched(&|b| b[second + 8] = 0), Some(FormatError::BadHeader));
    }
    // a bitmap whose size does not fit the width and height: raw too long / too short
    let mut b = made(Encoding::Raw);
    let second = HEADER_LEN + ENTRY_LEN;
    b[second + 7] += 1; // the comma is wider by one
    assert_eq!(Font2::parse(&b).err(), Some(FormatError::BadData));
    // a run-length stream that covers too many or too few pixels
    let mut b = made(Encoding::Rle);
    b[second + 7] += 1;
    assert_eq!(Font2::parse(&b).err(), Some(FormatError::BadData));
    let mut b = made(Encoding::Rle);
    b[second + 8] -= 1;
    assert_eq!(Font2::parse(&b).err(), Some(FormatError::BadData));
}

#[test]
fn a_version_1_file_is_still_read_by_the_old_decoder_and_not_taken_for_version_2() {
    let v1 = crate::font::encode(5, 3, &[('a', &[1, 2, 3])]).unwrap();
    assert!(crate::font::Font::parse(&v1).is_ok());
    assert_eq!(Font2::parse(&v1).err(), Some(FormatError::UnsupportedVersion(1)));
    let v2 = made(Encoding::Rle);
    assert_eq!(crate::font::Font::parse(&v2).err(), Some(FormatError::UnsupportedVersion(2)));
}

#[test]
fn random_damage_never_panics() {
    let mut state = 12345u32;
    let mut next = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 8) as usize
    };
    for encoding in [Encoding::Raw, Encoding::Rle] {
        let good = made(encoding);
        for _ in 0..3000 {
            let mut b = good.clone();
            for _ in 0..1 + next() % 3 {
                let i = next() % b.len();
                b[i] = next() as u8;
            }
            // a file that still parses can be drawn without a panic
            if let Ok(font) = Font2::parse(&b) {
                let mut sink = vec![0u8; 256 * 256];
                for g in font.iter() {
                    g.decode(&mut sink).unwrap();
                }
                let _ = font.text_width("Hb? €");
            }
        }
    }
}

#[test]
fn opening_a_font_gives_the_same_glyphs_as_parsing_it_without_looking_at_the_bitmaps() {
    for encoding in [Encoding::Raw, Encoding::Rle] {
        let bytes = made(encoding);
        let (parsed, opened) = (Font2::parse(&bytes).unwrap(), Font2::open(&bytes).unwrap());
        assert_eq!((parsed.size(), parsed.line_height(), parsed.ascent(), parsed.len()), (opened.size(), opened.line_height(), opened.ascent(), opened.len()));
        for c in "bHÄ,€ ?".chars() {
            let (a, b) = (parsed.glyph(c).unwrap(), opened.glyph(c).unwrap());
            assert_eq!((a.advance, a.bearing_x, a.bearing_y, a.width, a.height), (b.advance, b.bearing_x, b.bearing_y, b.width, b.height));
            let (mut x, mut y) = (vec![0u8; a.pixels()], vec![0u8; a.pixels()]);
            a.decode(&mut x).unwrap();
            b.decode(&mut y).unwrap();
            assert_eq!(x, y);
        }
    }
}

#[test]
fn opening_still_refuses_a_wrong_header_or_length_and_shredded_bitmaps_are_drawn_without_a_panic() {
    let good = made(Encoding::Rle);
    assert_eq!(Font2::open(&good[..10]).err(), Some(FormatError::TooShort));
    assert_eq!(Font2::open(&good[..good.len() - 1]).err(), Some(FormatError::TooShort));
    let mut bad = good.clone();
    bad[4] = 9;
    assert_eq!(Font2::open(&bad).err(), Some(FormatError::UnsupportedVersion(9)));
    // the glyph data is not looked at: shredded bitmaps open, and drawing them stays safe
    let mut state = 99u32;
    for _ in 0..2000 {
        let mut b = good.clone();
        for _ in 0..4 {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let i = HEADER_LEN + (state >> 8) as usize % (b.len() - HEADER_LEN);
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            b[i] = (state >> 8) as u8;
        }
        if let Ok(font) = Font2::open(&b) {
            let mut sink = vec![0u8; 256 * 256];
            for c in "Hb?,€Ä".chars() {
                if let Some(g) = font.glyph_or_fallback(c) {
                    let _ = g.decode(&mut sink);
                    g.for_each_pixel(|_, _, _| {});
                }
            }
            let _ = font.text_width("Hb? €");
        }
    }
}

/// A font with one glyph, 2 x 2 pixels, whose bitmap bytes are `bitmaps` whatever they say: bytes that did not go
/// through `parse` (the header is right, so `open` takes them).
fn two_by_two(encoding: Encoding, bitmaps: &[u8]) -> Vec<u8> {
    let alpha = [255u8; 4];
    let glyph = GlyphInput { ch: 'a', advance: 3, bearing_x: 0, bearing_y: 2, width: 2, height: 2, alpha: &alpha };
    let mut bytes = encode(8, 10, 8, encoding, &[glyph]).unwrap();
    bytes.truncate(HEADER_LEN + ENTRY_LEN);
    bytes.extend_from_slice(bitmaps);
    bytes[12..16].copy_from_slice(&(bitmaps.len() as u32).to_le_bytes());
    bytes
}

#[test]
fn a_bitmap_that_covers_more_than_its_glyph_is_cut_off_instead_of_panicking() {
    let cases: [(Encoding, &[u8]); 5] = [
        // five solid runs of 64: the example of the review
        (Encoding::Rle, &[0xFF; 5]),
        // a literal run of seven pixels in a glyph of four
        (Encoding::Rle, &[0x06, 255, 255, 255, 255, 9, 9, 9]),
        // a run that ends inside the glyph is followed by one that starts outside it
        (Encoding::Rle, &[0xC1, 0xC3, 0xC3]),
        // a raw bitmap with more bytes than pixels
        (Encoding::Raw, &[255, 255, 255, 255, 255, 255, 255]),
        (Encoding::Raw, &[255; 70]),
    ];
    for (encoding, bitmaps) in cases {
        let bytes = two_by_two(encoding, bitmaps);
        assert!(Font2::parse(&bytes).is_err(), "{bitmaps:?} is no good file");
        let g = Font2::open(&bytes).unwrap().glyph('a').unwrap();
        let mut seen = Vec::new();
        g.for_each_pixel(|x, y, a| seen.push((x, y, a)));
        assert_eq!(seen.len(), 4, "{bitmaps:?}");
        assert_eq!(seen, [(0, 0, 255), (1, 0, 255), (0, 1, 255), (1, 1, 255)], "{bitmaps:?}");
        let mut out = [0u8; 4];
        g.decode(&mut out).unwrap();
        assert_eq!(out, [255; 4]);
    }
}

/// The walk over the pixels as it was before it counted x and y along (a `%` and a `/` for every pixel). For every
/// glyph of a good file the new one has to call back exactly the same.
fn reference_walk(g: &Glyph, mut f: impl FnMut(u8, u8, u8)) {
    let w = usize::from(g.width);
    if w == 0 {
        return;
    }
    let mut emit = |pos: usize, a: u8| {
        if a != 0 {
            f((pos % w) as u8, (pos / w) as u8, a);
        }
    };
    match g.encoding {
        Encoding::Raw => {
            for (pos, &a) in g.data.iter().enumerate() {
                emit(pos, a);
            }
        }
        Encoding::Rle => {
            let (mut at, mut pos) = (0usize, 0usize);
            while let Some(&token) = g.data.get(at) {
                at += 1;
                if token & 0x80 == 0 {
                    let n = usize::from(token & 0x7F) + 1;
                    let Some(run) = g.data.get(at..at + n) else { return };
                    for (k, &a) in run.iter().enumerate() {
                        emit(pos + k, a);
                    }
                    at += n;
                    pos += n;
                } else {
                    let n = usize::from(token & 0x3F) + 1;
                    if token & 0x40 != 0 {
                        for k in 0..n {
                            emit(pos + k, 255);
                        }
                    }
                    pos += n;
                }
            }
        }
    }
}

#[test]
fn the_pixel_walk_gives_the_same_pixels_in_the_same_order_as_the_one_with_a_division_per_pixel() {
    let mut state = 7u32;
    let mut next = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 8) as u8
    };
    // widths and heights around the borders of the runs (64 and 128) and of a row, and the biggest glyph
    let sizes = [(1, 1), (1, 70), (70, 1), (2, 2), (3, 5), (7, 9), (13, 17), (63, 3), (64, 3), (65, 3), (127, 2), (128, 2), (129, 2), (255, 255)];
    let mut list = Vec::new();
    for (i, &(w, h)) in sizes.iter().enumerate() {
        // a third clear, a third solid, the rest soft: runs of every kind, long and short
        let alpha: Vec<u8> = (0..usize::from(w) * usize::from(h)).map(|k| match (k / 5 + usize::from(next() % 3)) % 3 { 0 => 0, 1 => 255, _ => next() | 1 }).collect();
        list.push((char::from_u32(0x3B1 + i as u32).unwrap(), w, h, alpha));
    }
    // and the glyphs of the test font and a glyph without a picture
    let mut owned_list = sample();
    owned_list.push(owned('!', 3, 0, 0, 0));
    for encoding in [Encoding::Raw, Encoding::Rle] {
        let mut glyphs: Vec<GlyphInput> = list.iter().map(|(ch, w, h, alpha)| GlyphInput { ch: *ch, advance: 5, bearing_x: 0, bearing_y: 1, width: *w, height: *h, alpha }).collect();
        glyphs.extend(inputs(&owned_list));
        let bytes = encode(16, 19, 14, encoding, &glyphs).unwrap();
        let font = Font2::parse(&bytes).unwrap();
        let mut checked = 0;
        for g in font.iter() {
            let (mut new, mut old) = (Vec::new(), Vec::new());
            g.for_each_pixel(|x, y, a| new.push((x, y, a)));
            reference_walk(&g, |x, y, a| old.push((x, y, a)));
            assert_eq!(new, old, "{:?} as {encoding:?}", g.ch);
            checked += new.len();
        }
        assert!(checked > 10_000, "the glyphs hold pixels: {checked}");
    }
}
