//! Drawing the glyphs of a [`font2`](crate::font2) font into an RGB565 pixel buffer (what the
//! firmware and the simulator draw their screens into). Pure functions on slices, no allocation.
//!
//! The buffer holds native RGB565 values, one `u16` per pixel, rows from the top. A glyph is a
//! mask of alpha values: the text color is mixed into the pixels below by that alpha, so the soft
//! edges of the letters blend into any background.
use crate::font2::{Font2, Glyph};

/// `dst` moved towards `src` by `a / 255`; the same rounding as `hw-drivers::sprite::blend565`.
#[inline]
pub fn blend565(dst: u16, src: u16, a: u8) -> u16 {
    if a == 0 {
        return dst;
    }
    if a == 255 {
        return src;
    }
    let a = u32::from(a);
    let mix = |d: u32, s: u32| (s * a + d * (255 - a) + 127) / 255;
    let r = mix(u32::from((dst >> 11) & 31), u32::from((src >> 11) & 31));
    let g = mix(u32::from((dst >> 5) & 63), u32::from((src >> 5) & 63));
    let b = mix(u32::from(dst & 31), u32::from(src & 31));
    ((r << 11) | (g << 5) | b) as u16
}

/// Blend the bitmap of `glyph` into `dst` (`dst_w` x `dst_h` pixels) with its top left corner at
/// (`x`, `y`), in the color `color565`. Parts outside the buffer are cut off. This is the corner of
/// the bitmap, not the pen: [`draw_text`] adds the bearings. A buffer shorter than
/// `dst_w * dst_h` is only drawn into as far as it goes.
pub fn blend_glyph(dst: &mut [u16], dst_w: usize, dst_h: usize, x: i32, y: i32, glyph: &Glyph, color565: u16) {
    let (w, h) = (i64::from(glyph.width), i64::from(glyph.height));
    let (x, y) = (i64::from(x), i64::from(y));
    if w == 0 || h == 0 || dst_w == 0 || x >= dst_w as i64 || y >= dst_h as i64 || x + w <= 0 || y + h <= 0 {
        return;
    }
    glyph.for_each_pixel(|px, py, a| {
        let (dx, dy) = (x + i64::from(px), y + i64::from(py));
        if dx < 0 || dy < 0 || dx >= dst_w as i64 || dy >= dst_h as i64 {
            return;
        }
        if let Some(p) = dst.get_mut(dy as usize * dst_w + dx as usize) {
            *p = blend565(*p, color565, a);
        }
    });
}

/// Draw `text` on one line with the pen at `x` and the top of the line at `y` (the baseline is
/// `y + font.ascent()` rows lower). Characters the font lacks are drawn as its fallback glyph.
/// Returns the pen position after the text, so the caller can continue or measure.
#[allow(clippy::too_many_arguments)]
pub fn draw_text(dst: &mut [u16], dst_w: usize, dst_h: usize, x: i32, y: i32, font: &Font2, text: &str, color565: u16) -> i32 {
    let baseline = y + i32::from(font.ascent());
    let mut pen = x;
    for c in text.chars() {
        if let Some(g) = font.glyph_or_fallback(c) {
            blend_glyph(dst, dst_w, dst_h, pen + i32::from(g.bearing_x), baseline - i32::from(g.bearing_y), &g, color565);
            pen += i32::from(g.advance);
        } else {
            pen += i32::from(font.advance(c));
        }
    }
    pen
}

#[cfg(test)]
mod tests;
