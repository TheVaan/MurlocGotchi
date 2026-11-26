//! RGB565 + 8-bit alpha sprite blitting and a generated test sprite.
//!
//! A sprite is stored as a pixel array (RGB565, little-endian `u16`) plus a
//! parallel alpha array. 240x240 RGB565 is 115 KB raw; the render-test target of
//! ~31 KB/frame needs compression (transparency RLE) which lives in `assets-format`.

#[derive(Clone, Copy)]
pub struct Sprite<'a> {
    pub width: u16,
    pub height: u16,
    pub pixels: &'a [u16],
    pub alpha: &'a [u8],
}

pub const fn rgb565(r: u8, g: u8, b: u8) -> u16 {
    ((r as u16 & 0xF8) << 8) | ((g as u16 & 0xFC) << 3) | (b as u16 >> 3)
}

#[inline]
pub fn blend565(dst: u16, src: u16, a: u8) -> u16 {
    if a == 0 {
        return dst;
    }
    if a == 255 {
        return src;
    }
    let a = a as u32;
    let mix = |d: u32, s: u32| (s * a + d * (255 - a) + 127) / 255;
    let r = mix(((dst >> 11) & 31) as u32, ((src >> 11) & 31) as u32);
    let g = mix(((dst >> 5) & 63) as u32, ((src >> 5) & 63) as u32);
    let b = mix((dst & 31) as u32, (src & 31) as u32);
    ((r << 11) | (g << 5) | b) as u16
}

/// Blit `sprite` onto a framebuffer of `fb_w` x `fb_h` at (x, y) (may be partly off-screen).
/// The framebuffer holds native RGB565 values.
pub fn blit(fb: &mut [u16], fb_w: usize, fb_h: usize, sprite: &Sprite, x: i32, y: i32) {
    blit_impl::<false>(fb, fb_w, fb_h, sprite, x, y);
}

/// Like [`blit`] for a framebuffer that stores big-endian RGB565 (high byte first, as the
/// display's DMA wants it). Sprite pixels stay native RGB565.
pub fn blit_be(fb: &mut [u16], fb_w: usize, fb_h: usize, sprite: &Sprite, x: i32, y: i32) {
    blit_impl::<true>(fb, fb_w, fb_h, sprite, x, y);
}

fn blit_impl<const BE: bool>(
    fb: &mut [u16],
    fb_w: usize,
    fb_h: usize,
    sprite: &Sprite,
    x: i32,
    y: i32,
) {
    // Visible part of the sprite, so the inner loop needs no per-pixel clipping.
    let sx0 = (-x).max(0);
    let sx1 = (fb_w as i32 - x).min(sprite.width as i32);
    let sy0 = (-y).max(0);
    let sy1 = (fb_h as i32 - y).min(sprite.height as i32);
    if sx0 >= sx1 || sy0 >= sy1 {
        return;
    }
    for sy in sy0..sy1 {
        let src_row = sy as usize * sprite.width as usize;
        let dst_row = (y + sy) as usize * fb_w;
        for sx in sx0..sx1 {
            let a = sprite.alpha[src_row + sx as usize];
            if a == 0 {
                continue;
            }
            let di = dst_row + (x + sx) as usize;
            let src = sprite.pixels[src_row + sx as usize];
            fb[di] = if BE {
                if a == 255 {
                    src.swap_bytes()
                } else {
                    blend565(fb[di].swap_bytes(), src, a).swap_bytes()
                }
            } else {
                blend565(fb[di], src, a)
            };
        }
    }
}

/// Generate one frame of the procedural test sprite: a "pulsing" disc with a soft
/// anti-aliased edge. `frame` in 0..8 changes its radius. `size` is the square edge.
pub fn generate_test_frame(size: usize, frame: usize, pixels: &mut [u16], alpha: &mut [u8]) {
    let c = size as i32 / 2;
    let r_max = (size as i32 / 2 - 2) * (80 + 20 * ((frame % 8) as i32 * 2 - 7).abs().min(7) / 7) / 100;
    for y in 0..size {
        for x in 0..size {
            let (dx, dy) = (x as i32 - c, y as i32 - c);
            let d2 = dx * dx + dy * dy;
            let i = y * size + x;
            // 2 px soft edge, integer math only (no_std friendly).
            let (inner, outer) = ((r_max - 2).max(0), r_max);
            alpha[i] = if d2 <= inner * inner {
                255
            } else if d2 >= outer * outer {
                0
            } else {
                (255 * (outer * outer - d2) / (outer * outer - inner * inner)) as u8
            };
            let hue = (x * 255 / size) as u8;
            pixels[i] = rgb565(hue, 255 - hue, (frame as u8) * 30);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blend_edges() {
        assert_eq!(blend565(0x1234, 0xFFFF, 0), 0x1234);
        assert_eq!(blend565(0x1234, 0xFFFF, 255), 0xFFFF);
        assert_eq!(blend565(0x0000, 0xFFFF, 128) >> 11, 16);
    }

    #[test]
    fn blit_clips_and_blends() {
        let (px, al) = ([0xFFFFu16; 4], [255u8; 4]);
        let s = Sprite { width: 2, height: 2, pixels: &px, alpha: &al };
        let mut fb = [0u16; 9];
        blit(&mut fb, 3, 3, &s, 2, 2); // only top-left sprite pixel is visible
        assert_eq!(fb[8], 0xFFFF);
        assert_eq!(fb.iter().filter(|&&p| p != 0).count(), 1);
        blit(&mut fb, 3, 3, &s, -5, -5); // fully off-screen
    }

    #[test]
    fn blit_be_matches_blit_on_swapped_buffer() {
        // A 4x4 sprite with opaque, transparent and half-transparent pixels.
        let px: [u16; 16] = core::array::from_fn(|i| 0x1111u16.wrapping_mul(i as u16 + 1));
        let al: [u8; 16] = core::array::from_fn(|i| [0, 255, 128, 77][i % 4]);
        let s = Sprite { width: 4, height: 4, pixels: &px, alpha: &al };
        let bg: [u16; 36] = core::array::from_fn(|i| 0x0421u16.wrapping_mul(i as u16 + 3));

        let mut native = bg;
        blit(&mut native, 6, 6, &s, 1, 2);

        let mut swapped = bg.map(u16::swap_bytes);
        blit_be(&mut swapped, 6, 6, &s, 1, 2);

        assert_eq!(swapped.map(u16::swap_bytes), native);
    }

    #[test]
    fn blit_clips_every_edge() {
        let (px, al) = ([0xFFFFu16; 9], [255u8; 9]);
        let s = Sprite { width: 3, height: 3, pixels: &px, alpha: &al };
        let cases = [(-1, -1, 4), (3, 3, 4), (-2, 4, 1), (4, -2, 1), (0, 0, 9), (4, 0, 3), (5, 0, 0), (0, 5, 0)];
        for (x, y, visible) in cases {
            let mut fb = [0u16; 25];
            blit(&mut fb, 5, 5, &s, x, y);
            assert_eq!(fb.iter().filter(|&&p| p != 0).count(), visible, "at ({x},{y})");
        }
    }

    #[test]
    fn test_frame_has_transparent_corner_and_opaque_center() {
        let mut p = [0u16; 64 * 64];
        let mut a = [0u8; 64 * 64];
        for f in 0..8 {
            generate_test_frame(64, f, &mut p, &mut a);
            assert_eq!(a[0], 0);
            assert_eq!(a[32 * 64 + 32], 255);
        }
    }
}
