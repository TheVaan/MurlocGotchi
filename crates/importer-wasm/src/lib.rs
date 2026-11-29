//! The encoder of the web importer, as WebAssembly (`docs/planung/09-plan-phase-2.md`, block B).
//!
//! The importer page renders the frames of a creature in the browser and needs them in the very
//! format the firmware reads (`murlocgotchi-assets-format`, `.mgi`). Instead of a second encoder
//! in JavaScript the page calls this crate, built for `wasm32-unknown-unknown`. The interface is
//! plain C functions on the memory of the module (no wasm-bindgen): the page asks for a buffer
//! with [`mg_alloc`], writes the RGBA frames into it, calls [`mg_encode_animation`], reads the
//! result and gives both buffers back with [`mg_free`].
#![allow(unknown_lints, clippy::chunks_exact_with_const_size)]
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

/// RGBA frames (8 bits a channel, rows from the top, all frames after each other) to a `.mgi`
/// file with alpha, run-length coded. `premultiplied` says the colors were multiplied with alpha.
pub fn encode_rgba_animation(rgba: &[u8], width: u16, height: u16, frames: u16, fps: u8, premultiplied: bool) -> Result<Vec<u8>, FormatError> {
    let n = usize::from(width) * usize::from(height);
    if n == 0 || frames == 0 || rgba.len() != n * 4 * usize::from(frames) {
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
    let len = usize::from(w) * usize::from(h) * 4 * usize::from(f);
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
}
