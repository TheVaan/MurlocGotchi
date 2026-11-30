//! The frame buffer: 466 x 466 RGB565 pixels.
use crate::layout::Rect;
use crate::text::Fonts;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
use murlocgotchi_assets_format::font2::Glyph;
use murlocgotchi_assets_format::image::{Image, Span};
use murlocgotchi_assets_format::FormatError;
use murlocgotchi_hw_drivers::sprite::{blend565, blit, blit_be, Sprite};

pub const W: usize = 466;
pub const H: usize = 466;

pub use murlocgotchi_hw_drivers::sprite::rgb565;

/// Where the pixels live: in a buffer of its own (the simulator) or in one the caller already
/// has (the firmware draws straight into the display buffer).
enum Store<'a> {
    Owned(Vec<u16>),
    Borrowed(&'a mut [u16]),
}

/// The picture the panel shows. The firmware's buffer is big endian (what the display DMA wants,
/// `swap = true`); the simulator uses native values (`swap = false`). Colors given to the drawing
/// functions are always native RGB565.
///
/// A **clip rectangle** can limit all drawing to one area. Drawing the same scene with a clip
/// gives exactly the pixels a full drawing gives inside that area; this is how only the animated
/// part of the screen is redrawn and sent to the panel.
pub struct Framebuffer<'a> {
    px: Store<'a>,
    swap: bool,
    /// (x0, y0, x1, y1), end exclusive; always inside the panel.
    clip: (i32, i32, i32, i32),
    /// The proportional font text is drawn with (see [`crate::text`]); without one the built-in font.
    fonts: Option<Arc<Fonts>>,
    /// What was drawn as text and as buttons, when asked for (see [`Self::start_log`]).
    log: Option<Vec<Logged>>,
}

/// A text as it was drawn: the pixels it covers (the ink, end exclusive) and what it was drawn with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextBox {
    pub text: String,
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
    pub scale: i32,
    /// Whether the proportional font drew it (otherwise the built-in one).
    pub styled: bool,
}

/// One thing the log of a [`Framebuffer`] holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Logged {
    Text(TextBox),
    /// A button that was drawn (its text follows as `Text`).
    Button(Rect),
}

const NO_CLIP: (i32, i32, i32, i32) = (0, 0, W as i32, H as i32);

impl Framebuffer<'static> {
    pub fn new(swap: bool) -> Self {
        Self { px: Store::Owned(vec![0; W * H]), swap, clip: NO_CLIP, fonts: None, log: None }
    }
}

impl<'a> Framebuffer<'a> {
    /// Draw into a buffer the caller owns (`W * H` pixels).
    pub fn over(pixels: &'a mut [u16], swap: bool) -> Self {
        assert_eq!(pixels.len(), W * H);
        Self { px: Store::Borrowed(pixels), swap, clip: NO_CLIP, fonts: None, log: None }
    }

    fn px(&self) -> &[u16] {
        match &self.px {
            Store::Owned(v) => v,
            Store::Borrowed(s) => s,
        }
    }

    fn px_mut(&mut self) -> &mut [u16] {
        match &mut self.px {
            Store::Owned(v) => v,
            Store::Borrowed(s) => s,
        }
    }

    /// The font text is drawn with, if one was set: all text then uses it (see [`crate::text`]).
    pub fn fonts(&self) -> Option<Arc<Fonts>> {
        self.fonts.clone()
    }

    /// Draw text with `fonts` from now on, or with the built-in font again for `None`.
    pub fn set_fonts(&mut self, fonts: Option<Arc<Fonts>>) {
        self.fonts = fonts;
    }

    /// Start writing down every text and button that is drawn (for the layout tests and for
    /// finding out where a text went); `take_log` hands the list over. Costs nothing while off.
    pub fn start_log(&mut self) {
        self.log = Some(Vec::new());
    }

    /// What was logged since `start_log` (or the last `take_log`); the log goes on running.
    pub fn take_log(&mut self) -> Vec<Logged> {
        self.log.as_mut().map(core::mem::take).unwrap_or_default()
    }

    pub(crate) fn is_logging(&self) -> bool {
        self.log.is_some()
    }

    pub(crate) fn log_entry(&mut self, entry: Logged) {
        if let Some(l) = self.log.as_mut() {
            l.push(entry);
        }
    }

    /// Whether anything of the rectangle (x, y, w, h) lies inside the clip area.
    pub fn touches_clip(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        x < self.clip.2 && x + w > self.clip.0 && y < self.clip.3 && y + h > self.clip.1
    }

    /// Limit drawing to the rectangle (x, y, w, h), or lift the limit with `None`.
    pub fn set_clip(&mut self, r: Option<(i32, i32, i32, i32)>) {
        self.clip = match r {
            None => NO_CLIP,
            Some((x, y, w, h)) => (x.max(0), y.max(0), (x + w).min(W as i32), (y + h).min(H as i32)),
        };
    }

    /// The raw pixels, in the buffer's own byte order.
    pub fn pixels(&self) -> &[u16] {
        self.px()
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

    /// The color at (x, y) as a native RGB565 value (0 outside the panel).
    pub fn get(&self, x: i32, y: i32) -> u16 {
        if x < 0 || y < 0 || x >= W as i32 || y >= H as i32 {
            return 0;
        }
        self.enc(self.px()[y as usize * W + x as usize])
    }

    /// Fill the clip area (the whole picture without a clip) with one color.
    pub fn clear(&mut self, c: u16) {
        self.fill_rect(0, 0, W as i32, H as i32, c);
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u16) {
        let e = self.enc(c);
        let (x0, x1) = (x.max(self.clip.0), (x + w).min(self.clip.2));
        let (y0, y1) = (y.max(self.clip.1), (y + h).min(self.clip.3));
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let px = self.px_mut();
        for yy in y0..y1 {
            let row = yy as usize * W;
            px[row + x0 as usize..row + x1 as usize].fill(e);
        }
    }

    pub fn rect_outline(&mut self, x: i32, y: i32, w: i32, h: i32, t: i32, c: u16) {
        self.fill_rect(x, y, w, t, c);
        self.fill_rect(x, y + h - t, w, t, c);
        self.fill_rect(x, y, t, h, c);
        self.fill_rect(x + w - t, y, t, h, c);
    }

    /// Multiply every pixel of the clip area by `num / den` (darken, for the dimmed picture
    /// behind a menu).
    pub fn dim(&mut self, num: u32, den: u32) {
        // a text drawn before is only background now (the log forgets it)
        if let Some(l) = self.log.as_mut() {
            l.retain(|e| !matches!(e, Logged::Text(_)));
        }
        let (swap, clip) = (self.swap, self.clip);
        let px = self.px_mut();
        for y in clip.1..clip.3 {
            let row = y as usize * W;
            for p in &mut px[row + clip.0 as usize..row + clip.2 as usize] {
                let c = if swap { p.swap_bytes() } else { *p };
                let (r, g, b) = (u32::from(c >> 11) * num / den, u32::from((c >> 5) & 63) * num / den, u32::from(c & 31) * num / den);
                let n = ((r << 11) | (g << 5) | b) as u16;
                *p = if swap { n.swap_bytes() } else { n };
            }
        }
    }

    /// Copy an opaque picture of `w` x `h` native pixels to (x, y), clipped.
    pub fn copy_opaque(&mut self, pixels: &[u16], w: usize, h: usize, x: i32, y: i32) {
        let (sx0, sx1) = ((self.clip.0 - x).max(0), (self.clip.2 - x).min(w as i32));
        let (sy0, sy1) = ((self.clip.1 - y).max(0), (self.clip.3 - y).min(h as i32));
        if sx0 >= sx1 || sy0 >= sy1 {
            return;
        }
        let swap = self.swap;
        let px = self.px_mut();
        for sy in sy0..sy1 {
            let src = &pixels[sy as usize * w + sx0 as usize..sy as usize * w + sx1 as usize];
            let dst_start = (y + sy) as usize * W + (x + sx0) as usize;
            let dst = &mut px[dst_start..dst_start + src.len()];
            if swap {
                for (d, s) in dst.iter_mut().zip(src) {
                    *d = s.swap_bytes();
                }
            } else {
                dst.copy_from_slice(src);
            }
        }
    }

    /// Like [`Self::copy_opaque`], but straight from the bytes of a raw picture file (RGB565, two
    /// bytes per pixel, big endian): no decoding into a scratch buffer, and only the rows and
    /// columns inside the clip are touched.
    pub fn copy_opaque_be(&mut self, bytes: &[u8], w: usize, h: usize, x: i32, y: i32) {
        let (sx0, sx1) = ((self.clip.0 - x).max(0), (self.clip.2 - x).min(w as i32));
        let (sy0, sy1) = ((self.clip.1 - y).max(0), (self.clip.3 - y).min(h as i32));
        if sx0 >= sx1 || sy0 >= sy1 || bytes.len() < w * h * 2 {
            return;
        }
        let swap = self.swap;
        let px = self.px_mut();
        for sy in sy0..sy1 {
            let src = &bytes[(sy as usize * w + sx0 as usize) * 2..(sy as usize * w + sx1 as usize) * 2];
            let dst_start = (y + sy) as usize * W + (x + sx0) as usize;
            let dst = &mut px[dst_start..dst_start + src.len() / 2];
            for (i, d) in dst.iter_mut().enumerate() {
                let pair = [src[2 * i], src[2 * i + 1]];
                // a swapped buffer holds big-endian values: the file's byte order
                *d = if swap { u16::from_le_bytes(pair) } else { u16::from_be_bytes(pair) };
            }
        }
    }

    /// Blend a sprite (native pixels with an alpha channel) at (x, y), clipped.
    pub fn draw_sprite(&mut self, pixels: &[u16], alpha: &[u8], w: usize, h: usize, x: i32, y: i32) {
        if self.clip == NO_CLIP {
            let sprite = Sprite { width: w as u16, height: h as u16, pixels, alpha };
            let swap = self.swap;
            let px = self.px_mut();
            if swap {
                blit_be(px, W, H, &sprite, x, y);
            } else {
                blit(px, W, H, &sprite, x, y);
            }
            return;
        }
        let (sx0, sx1) = ((self.clip.0 - x).max(0), (self.clip.2 - x).min(w as i32));
        let (sy0, sy1) = ((self.clip.1 - y).max(0), (self.clip.3 - y).min(h as i32));
        let swap = self.swap;
        let px = self.px_mut();
        for sy in sy0..sy1.max(sy0) {
            for sx in sx0..sx1.max(sx0) {
                let i = sy as usize * w + sx as usize;
                let a = alpha[i];
                if a == 0 {
                    continue;
                }
                let d = (y + sy) as usize * W + (x + sx) as usize;
                let dst = if swap { px[d].swap_bytes() } else { px[d] };
                let out = blend565(dst, pixels[i], a);
                px[d] = if swap { out.swap_bytes() } else { out };
            }
        }
    }

    /// Draw one frame of a run-length sprite with transparency straight from its file bytes at
    /// (x, y), clipped. Gives exactly the pixels of decoding the frame and calling
    /// [`Self::draw_sprite`], but without the buffers: transparent runs and everything outside
    /// the clip cost almost nothing.
    pub fn draw_rle(&mut self, img: &Image, frame: u16, x: i32, y: i32) -> Result<(), FormatError> {
        let w = usize::from(img.width());
        let (clip, swap) = (self.clip, self.swap);
        let px = self.px_mut();
        let enc = |c: u16| if swap { c.swap_bytes() } else { c };
        let mut pos = 0usize;
        img.walk_spans(frame, |span| {
            let len = match span {
                Span::Clear(n) | Span::Solid(_, n) => n,
                Span::Pixels(b) => b.len() / 2,
                Span::Blended(b) => b.len() / 3,
            };
            if !matches!(span, Span::Clear(_)) {
                let mut done = 0;
                while done < len {
                    let p = pos + done;
                    let (row, col) = (p / w, p % w);
                    let n = (len - done).min(w - col);
                    let sy = y + row as i32;
                    let (sx0, sx1) = (x + col as i32, x + (col + n) as i32);
                    let (a, b) = (sx0.max(clip.0), sx1.min(clip.2));
                    if sy >= clip.1 && sy < clip.3 && a < b {
                        let skip = (a - sx0) as usize;
                        let start = sy as usize * W + a as usize;
                        let dst = &mut px[start..start + (b - a) as usize];
                        match span {
                            Span::Clear(_) => {}
                            Span::Solid(c, _) => dst.fill(enc(c)),
                            Span::Pixels(bytes) => {
                                for (k, d) in dst.iter_mut().enumerate() {
                                    let i = 2 * (done + skip + k);
                                    let pair = [bytes[i], bytes[i + 1]];
                                    // a swapped buffer holds big-endian values: the file's order
                                    *d = if swap { u16::from_le_bytes(pair) } else { u16::from_be_bytes(pair) };
                                }
                            }
                            Span::Blended(bytes) => {
                                for (k, d) in dst.iter_mut().enumerate() {
                                    let i = 3 * (done + skip + k);
                                    if bytes[i + 2] != 0 {
                                        let c = u16::from_be_bytes([bytes[i], bytes[i + 1]]);
                                        *d = enc(blend565(enc(*d), c, bytes[i + 2]));
                                    }
                                }
                            }
                        }
                    }
                    done += n;
                }
            }
            pos += len;
        })
    }

    /// Blend the bitmap of a glyph of the proportional font into the picture with its top left
    /// corner at (x, y), every pixel of it `k` x `k` pixels big, in `color`. Clipped like all
    /// drawing; a glyph outside the clip area costs nothing.
    pub(crate) fn blend_glyph(&mut self, glyph: &Glyph, x: i32, y: i32, k: i32, color: u16) {
        let (w, h) = (i32::from(glyph.width) * k, i32::from(glyph.height) * k);
        if w == 0 || !self.touches_clip(x, y, w, h) {
            return;
        }
        let (clip, swap) = (self.clip, self.swap);
        let px = self.px_mut();
        glyph.for_each_pixel(|gx, gy, alpha| {
            let (left, top) = (x + i32::from(gx) * k, y + i32::from(gy) * k);
            for py in top.max(clip.1)..(top + k).min(clip.3) {
                for pxx in left.max(clip.0)..(left + k).min(clip.2) {
                    let i = py as usize * W + pxx as usize;
                    let below = if swap { px[i].swap_bytes() } else { px[i] };
                    let out = blend565(below, color, alpha);
                    px[i] = if swap { out.swap_bytes() } else { out };
                }
            }
        });
    }

    /// 8-bit RGB bytes of the whole picture (for screenshots).
    pub fn to_rgb(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(W * H * 3);
        for &p in self.px() {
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
pub fn fill_circle(fb: &mut Framebuffer<'_>, cx: i32, cy: i32, r: i32, c: u16) {
    for y in -r..=r {
        // one horizontal span per row instead of a pixel at a time
        let half = isqrt(r * r - y * y);
        fb.fill_rect(cx - half, cy + y, 2 * half + 1, 1, c);
    }
}

fn isqrt(n: i32) -> i32 {
    let mut x = 0;
    while (x + 1) * (x + 1) <= n {
        x += 1;
    }
    x
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clip_limits_every_kind_of_drawing_to_its_area() {
        let red = rgb565(255, 0, 0);
        for swap in [false, true] {
            let mut fb = Framebuffer::new(swap);
            fb.set_clip(Some((100, 100, 50, 50)));
            fb.fill_rect(0, 0, 466, 466, red);
            fb.copy_opaque(&[red; 400], 20, 20, 90, 90); // overlaps the corner of the clip
            let alpha = [255u8; 400];
            fb.draw_sprite(&[red; 400], &alpha, 20, 20, 140, 140);
            let lit: Vec<(i32, i32)> = (0..466).flat_map(|y| (0..466).map(move |x| (x, y))).filter(|&(x, y)| fb.get(x, y) == red).collect();
            assert!(!lit.is_empty());
            assert!(lit.iter().all(|&(x, y)| (100..150).contains(&x) && (100..150).contains(&y)), "swap {swap}");
            // dim also stays inside
            fb.dim(1, 2);
            assert_eq!(fb.get(0, 0), 0);
        }
    }

    #[test]
    fn drawing_a_run_length_frame_directly_equals_decoding_and_blending_it() {
        use murlocgotchi_gen_assets::generate_all;
        let files = generate_all();
        for name in ["spr/b0idle.mgi", "spr/a1eat.mgi", "spr/a0play.mgi", "spr/b1sleep.mgi", "spr/egg.mgi", "icons/heart.mgi", "spr/poop.mgi"] {
            let bytes = &files.iter().find(|a| a.path == name).unwrap().bytes;
            let img = Image::parse(bytes).unwrap();
            let (w, h) = (usize::from(img.width()), usize::from(img.height()));
            let (mut pixels, mut alpha) = (vec![0u16; w * h], vec![0u8; w * h]);
            for swap in [false, true] {
                for (x, y, clip) in [(113, 128, None), (113, 128, Some((143, 118, 201, 237))), (90, 100, Some((100, 110, 30, 25))), (-10, 440, None), (440, -20, Some((0, 0, 466, 466)))] {
                    for frame in 0..img.frames().min(3) {
                        img.decode_frame(frame, &mut pixels, &mut alpha).unwrap();
                        let (mut a, mut b) = (Framebuffer::new(swap), Framebuffer::new(swap));
                        for fb in [&mut a, &mut b] {
                            fb.fill_rect(0, 0, 466, 466, rgb565(40, 90, 60)); // something to blend over
                            fb.set_clip(clip);
                        }
                        a.draw_sprite(&pixels, &alpha, w, h, x, y);
                        b.draw_rle(&img, frame, x, y).unwrap();
                        assert!(a.pixels() == b.pixels(), "{name} frame {frame} at ({x}, {y}) clip {clip:?} swap {swap}");
                    }
                }
            }
        }
    }

    #[test]
    fn copying_from_file_bytes_equals_copying_decoded_pixels() {
        let (w, h) = (30usize, 20usize);
        let pixels: Vec<u16> = (0..w * h).map(|i| (i as u16).wrapping_mul(2711).wrapping_add(5)).collect();
        let bytes: Vec<u8> = pixels.iter().flat_map(|p| p.to_be_bytes()).collect();
        for swap in [false, true] {
            for clip in [None, Some((100, 90, 12, 9)), Some((0, 0, 20, 20)), Some((440, 450, 40, 40))] {
                let (mut a, mut b) = (Framebuffer::new(swap), Framebuffer::new(swap));
                a.set_clip(clip);
                b.set_clip(clip);
                a.copy_opaque(&pixels, w, h, 95, 85);
                b.copy_opaque_be(&bytes, w, h, 95, 85);
                assert!(a.pixels() == b.pixels(), "swap {swap}, clip {clip:?}");
            }
        }
    }

    #[test]
    fn a_clipped_sprite_equals_the_same_part_of_an_unclipped_one() {
        let pixels: Vec<u16> = (0..60 * 60).map(|i| (i * 37) as u16).collect();
        let alpha: Vec<u8> = (0..60 * 60).map(|i| (i % 256) as u8).collect();
        for swap in [false, true] {
            let mut full = Framebuffer::new(swap);
            full.fill_rect(0, 0, 466, 466, rgb565(10, 20, 30));
            full.draw_sprite(&pixels, &alpha, 60, 60, 80, 70);
            let mut clipped = Framebuffer::new(swap);
            clipped.fill_rect(0, 0, 466, 466, rgb565(10, 20, 30));
            clipped.set_clip(Some((95, 85, 30, 25)));
            clipped.draw_sprite(&pixels, &alpha, 60, 60, 80, 70);
            for y in 0..466 {
                for x in 0..466 {
                    let inside = (95..125).contains(&x) && (85..110).contains(&y);
                    let want = if inside { full.get(x, y) } else { rgb565(10, 20, 30) };
                    assert_eq!(clipped.get(x, y), want, "({x}, {y}) swap {swap}");
                }
            }
        }
    }

    #[test]
    fn a_framebuffer_over_a_borrowed_slice_draws_into_it() {
        let mut buf = vec![0u16; W * H];
        {
            let mut fb = Framebuffer::over(&mut buf, true);
            fb.fill_rect(5, 5, 2, 2, rgb565(255, 255, 255));
        }
        assert_eq!(buf[5 * W + 5], 0xFFFF);
        assert_eq!(buf[0], 0);
    }

    #[test]
    fn circles_have_the_right_size() {
        let mut fb = Framebuffer::new(false);
        fill_circle(&mut fb, 100, 100, 10, 0xFFFF);
        assert_eq!(fb.get(100, 100), 0xFFFF);
        assert_eq!(fb.get(110, 100), 0xFFFF);
        assert_eq!(fb.get(111, 100), 0);
        assert_eq!(fb.get(108, 108), 0);
    }
}
