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
pub fn blit(fb: &mut [u16], fb_w: usize, fb_h: usize, sprite: &Sprite, x: i32, y: i32) {
    for sy in 0..sprite.height as i32 {
        let dy = y + sy;
        if dy < 0 || dy >= fb_h as i32 {
            continue;
        }
        for sx in 0..sprite.width as i32 {
            let dx = x + sx;
            if dx < 0 || dx >= fb_w as i32 {
                continue;
            }
            let si = (sy as usize) * sprite.width as usize + sx as usize;
            let di = dy as usize * fb_w + dx as usize;
            fb[di] = blend565(fb[di], sprite.pixels[si], sprite.alpha[si]);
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
