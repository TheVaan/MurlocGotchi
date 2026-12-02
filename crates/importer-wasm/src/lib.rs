//! The encoder of the web importer, as WebAssembly (`docs/planung/09-plan-phase-2.md`, block B).
//!
//! The importer page renders the frames of a creature in the browser and needs them in the very
//! format the firmware reads (`murlocgotchi-assets-format`, `.mgi`). Instead of a second encoder
//! in JavaScript the page calls this crate, built for `wasm32-unknown-unknown`. The interface is
//! plain C functions on the memory of the module (no wasm-bindgen): the page asks for a buffer
//! with [`mg_alloc`], writes the RGBA frames into it, calls [`mg_encode_animation`], reads the
//! result and gives both buffers back with [`mg_free`].
//!
//! The same goes for fonts: [`mg_encode_font`] takes the glyph bitmaps the page rendered from a
//! TrueType file and makes a `.mgf` version 2 file (`murlocgotchi_assets_format::font2`).
#![allow(unknown_lints, clippy::chunks_exact_to_as_chunks, clippy::manual_is_multiple_of)]
use murlocgotchi_assets_format::font2;
use murlocgotchi_assets_format::image::{encode, Encoding, Frame};
use murlocgotchi_assets_format::FormatError;

/// An alpha below this is taken as fully transparent and one above [`OPAQUE_FROM`] as fully
/// opaque. The soft edges of a rendered sprite would otherwise fill the file with partly
/// transparent runs (3 bytes a pixel) for a difference nobody sees on the panel.
const CLEAR_BELOW: u8 = 8;
const OPAQUE_FROM: u8 = 247;

/// RGB565 of 8-bit channels, rounded down like the generator of the placeholder art.
fn to_565(r: u8, g: u8, b: u8) -> u16 {
    (u16::from(r >> 3) << 11) | (u16::from(g >> 2) << 5) | u16::from(b >> 3)
}

/// Undo a premultiplied alpha: a WebGL canvas hands out colors already multiplied with alpha.
fn unpremultiply(c: u8, a: u8) -> u8 {
    ((u32::from(c) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8
}

/// Bytes of `frames` RGBA frames of `width` x `height`; `None` if that does not fit the 32 bits of
/// the memory of the module. Calculated in 32 bits on every target (that is what `usize` is in the
/// module), so a host test sees what the page would get: 32768 x 32768 x 1 would wrap to 0 and
/// 2048 x 2048 x 257 to the size of one picture.
pub fn rgba_len(width: u16, height: u16, frames: u16) -> Option<usize> {
    let pixels = u32::from(width) * u32::from(height); // (at most 65535 * 65535, that fits)
    let len = pixels.checked_mul(4)?.checked_mul(u32::from(frames))?;
    usize::try_from(len).ok()
}

/// Bytes of `count` glyph records, `None` if that does not fit 32 bits (see [`rgba_len`]).
pub fn records_len(count: u32) -> Option<usize> {
    usize::try_from(count.checked_mul(GLYPH_RECORD_LEN as u32)?).ok()
}

/// RGBA frames (8 bits a channel, rows from the top, all frames after each other) to a `.mgi`
/// file with alpha, run-length coded. `premultiplied` says the colors were multiplied with alpha.
pub fn encode_rgba_animation(rgba: &[u8], width: u16, height: u16, frames: u16, fps: u8, premultiplied: bool) -> Result<Vec<u8>, FormatError> {
    let n = usize::from(width) * usize::from(height);
    if n == 0 || frames == 0 || Some(rgba.len()) != rgba_len(width, height, frames) {
        return Err(FormatError::BadData);
    }
    let mut pixels: Vec<Vec<u16>> = Vec::with_capacity(usize::from(frames));
    let mut alphas: Vec<Vec<u8>> = Vec::with_capacity(usize::from(frames));
    for frame in rgba.chunks_exact(n * 4) {
        let mut p = Vec::with_capacity(n);
        let mut al = Vec::with_capacity(n);
        for px in frame.chunks_exact(4) {
            let a = match px[3] {
                a if a < CLEAR_BELOW => 0,
                a if a > OPAQUE_FROM => 255,
                a => a,
            };
            al.push(a);
            p.push(if a == 0 {
                0
            } else if premultiplied && a < 255 {
                to_565(unpremultiply(px[0], a), unpremultiply(px[1], a), unpremultiply(px[2], a))
            } else {
                to_565(px[0], px[1], px[2])
            });
        }
        pixels.push(p);
        alphas.push(al);
    }
    let list: Vec<Frame> = pixels.iter().zip(alphas.iter()).map(|(p, a)| Frame { pixels: p, alpha: a }).collect();
    encode(width, height, fps, true, Encoding::Rle, &list)
}

// ---- fonts ----

/// Bytes of one glyph record of the glyph list given to [`mg_encode_font`].
pub const GLYPH_RECORD_LEN: usize = 9;

/// With `snap` an alpha below this is taken as empty and one above [`GLYPH_SOLID_FROM`] as solid
/// (the encoder then finds long runs of them; the difference is not visible on the panel).
const GLYPH_CLEAR_BELOW: u8 = 8;
const GLYPH_SOLID_FROM: u8 = 247;

/// A font from the glyph list of the page. `records` holds [`GLYPH_RECORD_LEN`] bytes per glyph:
/// code point (u32, little endian), advance (u8), bearing x (i8), bearing y (i8), bitmap width (u8),
/// bitmap height (u8). `alpha` holds the bitmaps one after the other in the order of the records,
/// `width * height` alpha bytes each, rows from the top (a glyph without a picture has width and
/// height 0 and no bytes). `rle` chooses the run-length encoding, `snap` rounds very weak and
/// very strong alpha values to 0 and 255. See `murlocgotchi_assets_format::font2` for the file.
pub fn encode_font_glyphs(size: u8, line_height: u8, ascent: u8, rle: bool, snap: bool, records: &[u8], alpha: &[u8]) -> Result<Vec<u8>, FormatError> {
    if records.len() % GLYPH_RECORD_LEN != 0 {
        return Err(FormatError::BadData);
    }
    let snapped: Vec<u8>;
    let alpha = if snap {
        snapped = alpha
            .iter()
            .map(|&a| match a {
                a if a < GLYPH_CLEAR_BELOW => 0,
                a if a > GLYPH_SOLID_FROM => 255,
                a => a,
            })
            .collect();
        &snapped[..]
    } else {
        alpha
    };
    let mut glyphs = Vec::with_capacity(records.len() / GLYPH_RECORD_LEN);
    let mut at = 0usize;
    for r in records.chunks_exact(GLYPH_RECORD_LEN) {
        let ch = char::from_u32(u32::from_le_bytes([r[0], r[1], r[2], r[3]])).ok_or(FormatError::BadData)?;
        let (width, height) = (r[7], r[8]);
        let n = usize::from(width) * usize::from(height);
        let bitmap = alpha.get(at..at.checked_add(n).ok_or(FormatError::BadData)?).ok_or(FormatError::BadData)?;
        at += n;
        glyphs.push(font2::GlyphInput { ch, advance: r[4], bearing_x: r[5] as i8, bearing_y: r[6] as i8, width, height, alpha: bitmap });
    }
    if at != alpha.len() {
        return Err(FormatError::BadData);
    }
    font2::encode(size, line_height, ascent, if rle { font2::Encoding::Rle } else { font2::Encoding::Raw }, &glyphs)
}

// ---- the C interface for the page ----

/// A buffer of `len` bytes in the memory of the module, for the page to write into or read from.
#[no_mangle]
pub extern "C" fn mg_alloc(len: usize) -> *mut u8 {
    let mut v = vec![0u8; len];
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

/// Give a buffer from [`mg_alloc`] or [`mg_encode_animation`] back (`len` as it was asked for or returned).
///
/// # Safety
/// `ptr` and `len` must be exactly a pointer and a length this module handed out, freed once.
#[no_mangle]
pub unsafe extern "C" fn mg_free(ptr: *mut u8, len: usize) {
    if !ptr.is_null() {
        drop(Vec::from_raw_parts(ptr, len, len));
    }
}

/// Encode `frames` RGBA frames of `width` x `height` at `rgba` (see [`encode_rgba_animation`]).
/// Returns a buffer with the file and writes its length to `out_len`; null when the input is wrong.
///
/// # Safety
/// `rgba` must point to `width * height * 4 * frames` readable bytes and `out_len` to a writable `usize`.
#[no_mangle]
pub unsafe extern "C" fn mg_encode_animation(rgba: *const u8, width: u32, height: u32, frames: u32, fps: u32, premultiplied: u32, out_len: *mut usize) -> *mut u8 {
    let (Ok(w), Ok(h), Ok(f), Ok(fps)) = (u16::try_from(width), u16::try_from(height), u16::try_from(frames), u8::try_from(fps)) else {
        return std::ptr::null_mut();
    };
    let Some(len) = rgba_len(w, h, f) else {
        return std::ptr::null_mut();
    };
    let data = std::slice::from_raw_parts(rgba, len);
    match encode_rgba_animation(data, w, h, f, fps, premultiplied != 0) {
        Ok(mut out) => {
            out.shrink_to_fit();
            *out_len = out.len();
            let p = out.as_mut_ptr();
            std::mem::forget(out);
            p
        }
        Err(_) => std::ptr::null_mut(),
    }
}

/// Encode a font, see [`encode_font_glyphs`]: `records` points to `count` glyph records
/// ([`GLYPH_RECORD_LEN`] bytes each) and `alpha` to `alpha_len` bytes. `flags`: bit 0 = run-length
/// coded, bit 1 = snap the alpha. Returns a buffer with the file and writes its length to
/// `out_len`; null when the input is wrong (a bitmap that does not fit the alpha bytes, a code
/// point that is no character, the same code point twice, a size of 0).
///
/// # Safety
/// `records` must point to `count * 9` and `alpha` to `alpha_len` readable bytes (`alpha` may be
/// null when `alpha_len` is 0), `out_len` to a writable `usize`.
#[no_mangle]
pub unsafe extern "C" fn mg_encode_font(size: u32, line_height: u32, ascent: u32, flags: u32, count: u32, records: *const u8, alpha: *const u8, alpha_len: usize, out_len: *mut usize) -> *mut u8 {
    let (Ok(size), Ok(line_height), Ok(ascent)) = (u8::try_from(size), u8::try_from(line_height), u8::try_from(ascent)) else {
        return std::ptr::null_mut();
    };
    let Some(records_bytes) = records_len(count) else {
        return std::ptr::null_mut();
    };
    let records = if count == 0 { &[][..] } else { std::slice::from_raw_parts(records, records_bytes) };
    let alpha = if alpha_len == 0 { &[][..] } else { std::slice::from_raw_parts(alpha, alpha_len) };
    match encode_font_glyphs(size, line_height, ascent, flags & 1 != 0, flags & 2 != 0, records, alpha) {
        Ok(mut out) => {
            out.shrink_to_fit();
            *out_len = out.len();
            let p = out.as_mut_ptr();
            std::mem::forget(out);
            p
        }
        Err(_) => std::ptr::null_mut(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use murlocgotchi_assets_format::image::Image;

    /// A disc with a soft edge on transparent ground, straight alpha.
    fn disc(w: usize, h: usize, shift: f32) -> Vec<u8> {
        let mut v = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                let d = (((x as f32 - w as f32 / 2.0 - shift).powi(2) + (y as f32 - h as f32 / 2.0).powi(2)).sqrt() - 10.0).clamp(0.0, 3.0);
                let a = (255.0 * (1.0 - d / 3.0)) as u8;
                v.extend_from_slice(&[200, (x * 4) as u8, 40, a]);
            }
        }
        v
    }

    #[test]
    fn the_file_decodes_to_the_pixels_that_went_in() {
        let (w, h) = (32usize, 24usize);
        let mut rgba = disc(w, h, 0.0);
        rgba.extend(disc(w, h, 3.0));
        let file = encode_rgba_animation(&rgba, w as u16, h as u16, 2, 6, false).unwrap();
        let img = Image::parse(&file).unwrap();
        assert_eq!((img.width(), img.height(), img.frames(), img.fps(), img.has_alpha()), (32, 24, 2, 6, true));
        let mut p = vec![0u16; w * h];
        let mut a = vec![0u8; w * h];
        for frame in 0..2usize {
            img.decode_frame(frame as u16, &mut p, &mut a).unwrap();
            for i in 0..w * h {
                let src = &rgba[(frame * w * h + i) * 4..][..4];
                let want_a = if src[3] < CLEAR_BELOW {
                    0
                } else if src[3] > OPAQUE_FROM {
                    255
                } else {
                    src[3]
                };
                assert_eq!(a[i], want_a, "frame {frame} pixel {i}");
                if want_a != 0 {
                    assert_eq!(p[i], to_565(src[0], src[1], src[2]), "frame {frame} pixel {i}");
                } else {
                    assert_eq!(p[i], 0);
                }
            }
        }
    }

    #[test]
    fn a_premultiplied_color_is_undone_and_wrong_sizes_are_refused() {
        // 200 at about half alpha is 100 premultiplied
        let rgba = [100u8, 50, 0, 128];
        let file = encode_rgba_animation(&rgba, 1, 1, 1, 0, true).unwrap();
        let img = Image::parse(&file).unwrap();
        let (mut p, mut a) = ([0u16], [0u8]);
        img.decode_frame(0, &mut p, &mut a).unwrap();
        assert_eq!(a[0], 128);
        assert_eq!(p[0], to_565(199, 100, 0)); // 100 * 255 / 128 and 50 * 255 / 128, rounded
        assert_eq!(encode_rgba_animation(&rgba, 2, 1, 1, 0, false), Err(FormatError::BadData));
        assert_eq!(encode_rgba_animation(&rgba, 1, 1, 0, 0, false), Err(FormatError::BadData));
    }

    #[test]
    fn soft_edges_become_hard_and_the_file_stays_small() {
        let (w, h) = (64usize, 64usize);
        let rgba = disc(w, h, 0.0);
        let file = encode_rgba_animation(&rgba, w as u16, h as u16, 1, 0, false).unwrap();
        let raw = w * h * 3;
        assert!(file.len() < raw / 2, "{} bytes for {raw} raw", file.len());
    }

    #[test]
    fn the_c_interface_round_trips() {
        let (w, h) = (16usize, 16usize);
        let rgba = disc(w, h, 0.0);
        unsafe {
            let input = mg_alloc(rgba.len());
            std::ptr::copy_nonoverlapping(rgba.as_ptr(), input, rgba.len());
            let mut len = 0usize;
            let out = mg_encode_animation(input, 16, 16, 1, 6, 0, &mut len);
            assert!(!out.is_null() && len > 16);
            let bytes = std::slice::from_raw_parts(out, len).to_vec();
            mg_free(out, len);
            assert!(Image::parse(&bytes).is_ok());
            // sizes that do not fit the header fields: null
            assert!(mg_encode_animation(input, 70_000, 1, 1, 0, 0, &mut len).is_null());
            mg_free(input, rgba.len());
        }
    }

    type TestGlyph = (char, u8, i8, i8, u8, u8, Vec<u8>);

    /// Glyph records and the alpha blob the way the page writes them.
    fn glyph_input(glyphs: &[TestGlyph]) -> (Vec<u8>, Vec<u8>) {
        let (mut records, mut alpha) = (Vec::new(), Vec::new());
        for (ch, advance, bx, by, w, h, a) in glyphs {
            records.extend_from_slice(&u32::from(*ch).to_le_bytes());
            records.extend_from_slice(&[*advance, *bx as u8, *by as u8, *w, *h]);
            alpha.extend_from_slice(a);
        }
        (records, alpha)
    }

    fn sample_glyphs() -> Vec<TestGlyph> {
        vec![
            ('ä', 9, 1, 11, 7, 11, (0..77).map(|i| if i % 5 == 0 { 255 } else if i % 3 == 0 { 0 } else { (i * 3) as u8 }).collect()),
            (' ', 5, 0, 0, 0, 0, vec![]),
            ('A', 12, 0, 12, 12, 12, vec![255; 144]),
        ]
    }

    #[test]
    fn a_font_decodes_with_the_firmware_decoder() {
        let (records, alpha) = glyph_input(&sample_glyphs());
        for rle in [false, true] {
            let file = encode_font_glyphs(16, 20, 15, rle, false, &records, &alpha).unwrap();
            let font = font2::Font2::parse(&file).unwrap();
            assert_eq!((font.size(), font.line_height(), font.ascent(), font.len()), (16, 20, 15, 3));
            for (ch, advance, bx, by, w, h, a) in sample_glyphs() {
                let g = font.glyph(ch).unwrap();
                assert_eq!((g.advance, g.bearing_x, g.bearing_y, g.width, g.height), (advance, bx, by, w, h));
                let mut out = vec![0u8; a.len()];
                g.decode(&mut out).unwrap();
                assert_eq!(out, a, "{ch:?}, rle {rle}");
            }
            assert_eq!(font.text_width("A ä"), 12 + 5 + 9);
        }
    }

    #[test]
    fn snapping_makes_runs_of_the_nearly_empty_and_the_nearly_solid() {
        let (records, blob) = glyph_input(&[('x', 9, 0, 8, 8, 1, vec![3, 7, 8, 100, 247, 248, 252, 255])]);
        let file = encode_font_glyphs(8, 10, 8, false, true, &records, &blob).unwrap();
        let mut out = [0u8; 8];
        font2::Font2::parse(&file).unwrap().glyph('x').unwrap().decode(&mut out).unwrap();
        assert_eq!(out, [0, 0, 8, 100, 247, 255, 255, 255]);
    }

    #[test]
    fn a_font_with_wrong_input_is_refused() {
        let (records, alpha) = glyph_input(&sample_glyphs());
        assert!(encode_font_glyphs(16, 20, 15, true, false, &records[..records.len() - 1], &alpha).is_err(), "a record cut short");
        assert!(encode_font_glyphs(16, 20, 15, true, false, &records, &alpha[..alpha.len() - 1]).is_err(), "too few alpha bytes");
        let mut more = alpha.clone();
        more.push(0);
        assert!(encode_font_glyphs(16, 20, 15, true, false, &records, &more).is_err(), "alpha bytes left over");
        assert!(encode_font_glyphs(0, 20, 15, true, false, &records, &alpha).is_err(), "size 0");
        let mut bad = records.clone();
        bad[..4].copy_from_slice(&0xD800u32.to_le_bytes());
        assert!(encode_font_glyphs(16, 20, 15, true, false, &bad, &alpha).is_err(), "a surrogate");
        let (twice, a2) = glyph_input(&[('a', 1, 0, 0, 1, 1, vec![9]), ('a', 1, 0, 0, 1, 1, vec![9])]);
        assert!(encode_font_glyphs(16, 20, 15, true, false, &twice, &a2).is_err(), "a code point twice");
    }

    #[test]
    fn the_c_interface_makes_a_font() {
        let (records, alpha) = glyph_input(&sample_glyphs());
        unsafe {
            let r = mg_alloc(records.len());
            std::ptr::copy_nonoverlapping(records.as_ptr(), r, records.len());
            let a = mg_alloc(alpha.len());
            std::ptr::copy_nonoverlapping(alpha.as_ptr(), a, alpha.len());
            let mut len = 0usize;
            let out = mg_encode_font(16, 20, 15, 3, 3, r, a, alpha.len(), &mut len);
            assert!(!out.is_null());
            let bytes = std::slice::from_raw_parts(out, len).to_vec();
            mg_free(out, len);
            let font = font2::Font2::parse(&bytes).unwrap();
            assert_eq!((font.len(), font.encoding()), (3, font2::Encoding::Rle));
            // a size that does not fit a byte, and alpha bytes that are not what the records say
            assert!(mg_encode_font(300, 20, 15, 0, 3, r, a, alpha.len(), &mut len).is_null());
            assert!(mg_encode_font(16, 20, 15, 0, 3, r, a, alpha.len() - 1, &mut len).is_null());
            mg_free(r, records.len());
            mg_free(a, alpha.len());
        }
    }

    #[test]
    fn sizes_that_wrap_around_in_32_bits_are_refused() {
        assert_eq!(rgba_len(100, 100, 3), Some(120_000));
        assert_eq!(rgba_len(1, 1, 1), Some(4));
        // 2^30 pixels of 4 bytes are 2^32: 0 in 32 bits
        assert_eq!(rgba_len(32768, 32768, 1), None);
        // 2^24 bytes a frame, 257 frames: the size of one picture (2^24) plus 2^32
        assert_eq!(rgba_len(2048, 2048, 257), None);
        assert_eq!(rgba_len(u16::MAX, u16::MAX, u16::MAX), None);
        // the biggest that still fits: 65535 * 16384 pixels are 2^30 - 16384, times 4 is 2^32 - 65536
        assert_eq!(rgba_len(u16::MAX, 16384, 1), Some(4_294_901_760));
        assert_eq!(rgba_len(2048, 2048, 255), Some(4_278_190_080));
        assert_eq!(records_len(3), Some(27));
        assert_eq!(records_len(477_218_588), Some(4_294_967_292));
        // 477218589 * 9 is 2^32 + 5
        assert_eq!(records_len(477_218_589), None);
        assert_eq!(records_len(u32::MAX), None);
        // the encoder itself never sees a buffer that does not match
        assert_eq!(encode_rgba_animation(&[0u8; 4], 32768, 32768, 1, 0, false), Err(FormatError::BadData));
    }

    #[test]
    fn the_c_interface_answers_null_for_sizes_that_wrap_around_without_reading_anything() {
        // the pointers point nowhere: the answer comes before the first byte is looked at
        let nowhere = std::ptr::NonNull::<u8>::dangling().as_ptr();
        let mut len = 0usize;
        unsafe {
            assert!(mg_encode_animation(nowhere, 32768, 32768, 1, 0, 0, &mut len).is_null());
            assert!(mg_encode_animation(nowhere, 2048, 2048, 257, 0, 0, &mut len).is_null());
            assert!(mg_encode_font(16, 20, 15, 0, 477_218_589, nowhere, nowhere, 0, &mut len).is_null());
            assert!(mg_encode_font(16, 20, 15, 0, u32::MAX, nowhere, nowhere, 0, &mut len).is_null());
        }
        assert_eq!(len, 0, "nothing was written");
    }
}
