//! The frame buffer: 466 x 466 RGB565 pixels.
use alloc::vec;
use alloc::vec::Vec;
use murlocgotchi_hw_drivers::sprite::{blit, blit_be, Sprite};

pub const W: usize = 466;
pub const H: usize = 466;

pub use murlocgotchi_hw_drivers::sprite::rgb565;

/// The picture the panel shows. The firmware's buffer is big endian (what the display DMA wants,
/// `swap = true`); the simulator uses native values (`swap = false`). Colors given to the drawing
/// functions are always native RGB565.
pub struct Framebuffer {
    px: Vec<u16>,
    swap: bool,
}

impl Framebuffer {
    pub fn new(swap: bool) -> Self {
        Self { px: vec![0; W * H], swap }
    }

    /// The raw pixels, in the buffer's own byte order.
    pub fn pixels(&self) -> &[u16] {
        &self.px
    }

    pub fn is_swapped(&self) -> bool {
        self.swap
    }

    fn enc(&self, c: u16) -> u16 {
        if self.swap {
            c.swap_bytes()
        } else {
            c
        }
    }

    /// The color at (x, y) as a native RGB565 value (0 outside).
    pub fn get(&self, x: i32, y: i32) -> u16 {
        if x < 0 || y < 0 || x >= W as i32 || y >= H as i32 {
            return 0;
        }
        self.enc(self.px[y as usize * W + x as usize])
    }

    /// Fill the whole picture with one color.
    pub fn clear(&mut self, c: u16) {
        let e = self.enc(c);
        self.px.fill(e);
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u16) {
        let e = self.enc(c);
        let (x0, x1) = (x.max(0), (x + w).min(W as i32));
        let (y0, y1) = (y.max(0), (y + h).min(H as i32));
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        for yy in y0..y1 {
            let row = yy as usize * W;
            self.px[row + x0 as usize..row + x1 as usize].fill(e);
        }
    }

    pub fn rect_outline(&mut self, x: i32, y: i32, w: i32, h: i32, t: i32, c: u16) {
        self.fill_rect(x, y, w, t, c);
        self.fill_rect(x, y + h - t, w, t, c);
        self.fill_rect(x, y, t, h, c);
        self.fill_rect(x + w - t, y, t, h, c);
    }

    /// Multiply every pixel by `num / den` (darken, for the dimmed picture behind a menu).
    pub fn dim(&mut self, num: u32, den: u32) {
        let swap = self.swap;
        for p in &mut self.px {
            let c = if swap { p.swap_bytes() } else { *p };
            let (r, g, b) = (u32::from(c >> 11) * num / den, u32::from((c >> 5) & 63) * num / den, u32::from(c & 31) * num / den);
            let n = ((r << 11) | (g << 5) | b) as u16;
            *p = if swap { n.swap_bytes() } else { n };
        }
    }

    /// Copy an opaque picture of `w` x `h` native pixels to (x, y), clipped.
    pub fn copy_opaque(&mut self, pixels: &[u16], w: usize, h: usize, x: i32, y: i32) {
        for sy in 0..h as i32 {
            let dy = y + sy;
            if dy < 0 || dy >= H as i32 {
                continue;
            }
            for sx in 0..w as i32 {
                let dx = x + sx;
                if dx < 0 || dx >= W as i32 {
                    continue;
                }
                let c = pixels[sy as usize * w + sx as usize];
                self.px[dy as usize * W + dx as usize] = self.enc(c);
            }
        }
    }

    /// Blend a sprite (native pixels with an alpha channel) at (x, y), clipped.
    pub fn draw_sprite(&mut self, pixels: &[u16], alpha: &[u8], w: usize, h: usize, x: i32, y: i32) {
        let sprite = Sprite { width: w as u16, height: h as u16, pixels, alpha };
        if self.swap {
            blit_be(&mut self.px, W, H, &sprite, x, y);
        } else {
            blit(&mut self.px, W, H, &sprite, x, y);
        }
    }

    /// 8-bit RGB bytes of the whole picture (for screenshots).
    pub fn to_rgb(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(W * H * 3);
        for &p in &self.px {
            let c = self.enc(p);
            let (r, g, b) = ((c >> 11) as u8, ((c >> 5) & 63) as u8, (c & 31) as u8);
            out.push((r << 3) | (r >> 2));
            out.push((g << 2) | (g >> 4));
            out.push((b << 3) | (b >> 2));
        }
        out
    }
}

/// A filled circle (used for fallbacks and small marks).
pub fn fill_circle(fb: &mut Framebuffer, cx: i32, cy: i32, r: i32, c: u16) {
    for y in -r..=r {
        for x in -r..=r {
            if x * x + y * y <= r * r {
                fb.fill_rect(cx + x, cy + y, 1, 1, c);
            }
        }
    }
}
