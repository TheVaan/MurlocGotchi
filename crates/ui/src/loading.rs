//! The loading screen: a white marble background with fine dark speckles and a blue spiral rune
//! (own drawing, a swirl made of overlapping discs along a spiral) that glows a little brighter
//! and dimmer again, over and over, while the game loads.
//!
//! The background is made once for the whole panel; the pulse redraws only the square around the
//! rune ([`LoadingScreen::BOX`]), so the firmware can send just that square to the panel.
use crate::fb::{rgb565, Framebuffer, H, W};
use crate::layout::Rect;
use alloc::vec;
use alloc::vec::Vec;

/// One breath (dark, bright, dark) takes this long.
pub const PULSE_MS: u64 = 2400;

const SIDE: usize = 264;
const BOX_X: i32 = (W as i32 - SIDE as i32) / 2;
const BOX_Y: i32 = (H as i32 - SIDE as i32) / 2;

/// The rune at its darkest and at its brightest (a slight but visible difference).
const RUNE_DARK: (u8, u8, u8) = (16, 138, 205);
const RUNE_LIGHT: (u8, u8, u8) = (44, 168, 228);
/// The glow around the rune.
const GLOW: (u8, u8, u8) = (120, 205, 255);

/// How bright the pulse is now: 0 (darkest) to 255 (brightest), smooth, repeating every
/// [`PULSE_MS`], starting dark.
pub fn pulse(now_ms: u64) -> u8 {
    let phase = (now_ms % PULSE_MS) as i64; // 0 to PULSE_MS
    let half = (PULSE_MS / 2) as i64;
    let tri = (half - (phase - half).abs()) * 1000 / half; // 0 to 1000 and back to 0
    let smooth = tri * tri * (3000 - 2 * tri) / 1_000_000; // smoothstep, 0 to 1000
    (smooth * 255 / 1000) as u8
}

fn hash(x: i32, y: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^ (h >> 15)
}

fn speck(x: i32, y: i32) -> bool {
    (hash(x, y) >> 8) & 0x3FF < 7
}

/// The marble at one pixel: warm white, a little darker toward the rim, with fine grain and
/// scattered dark speckles (some two pixels wide).
fn marble(x: i32, y: i32) -> u16 {
    let (dx, dy) = (x - W as i32 / 2, y - H as i32 / 2);
    let mut v = 240 - (dx * dx + dy * dy) / 11_000;
    let h = hash(x, y);
    v += (h & 3) as i32 - 1;
    if speck(x, y) || (speck(x - 1, y) && h & 1 == 0) {
        v = 120 + ((h >> 20) & 0x3F) as i32;
    }
    let v = v.clamp(0, 255) as u8;
    rgb565(v, v.saturating_sub(2), v.saturating_sub(7))
}

/// Sine and cosine (accurate to about 1e-5), for angles from 0 to about 100.
fn sin_cos(a: f32) -> (f32, f32) {
    const TAU: f32 = core::f32::consts::TAU;
    const PI: f32 = core::f32::consts::PI;
    const HALF_PI: f32 = core::f32::consts::FRAC_PI_2;
    let sin = |x: f32| -> f32 {
        // x in [-pi, pi] -> fold into [-pi/2, pi/2], then a Taylor series
        let x = if x > HALF_PI {
            PI - x
        } else if x < -HALF_PI {
            -PI - x
        } else {
            x
        };
        let x2 = x * x;
        x * (1.0 - x2 / 6.0 * (1.0 - x2 / 20.0 * (1.0 - x2 / 42.0 * (1.0 - x2 / 72.0))))
    };
    let wrap = |a: f32| -> f32 {
        let mut r = a - TAU * ((a / TAU) as i32 as f32);
        if r > PI {
            r -= TAU;
        } else if r < -PI {
            r += TAU;
        }
        r
    };
    (sin(wrap(a)), sin(wrap(a + HALF_PI)))
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The rune as coverage (0 to 255) in a `SIDE` x `SIDE` square: a ribbon that starts as a point at
/// the bottom left, winds counterclockwise about one and a half turns toward the middle,
/// gets thinner and ends in a round tip.
fn rune_mask() -> Vec<u8> {
    const TURNS: f32 = 1.6;
    const R_OUT: f32 = 108.0;
    const R_IN: f32 = 15.0;
    const H_MAX: f32 = 19.0;
    const STEPS: usize = 600;
    let mut mask = vec![0u8; SIDE * SIDE];
    let c = SIDE as f32 / 2.0;
    let start = 2.356 + 2.0 * core::f32::consts::TAU; // bottom left; decreasing = counterclockwise
    for i in 0..=STEPS {
        let t = i as f32 / STEPS as f32;
        let (s, co) = sin_cos(start - core::f32::consts::TAU * TURNS * t);
        let r = R_OUT + (R_IN - R_OUT) * t;
        let h = H_MAX * smoothstep(t / 0.2) * (0.45 + 0.55 * (1.0 - t));
        if h < 0.6 {
            continue;
        }
        let (px, py) = (c + r * co, c + r * s);
        let (x0, x1) = ((px - h - 1.0).max(0.0) as usize, ((px + h + 2.0) as usize).min(SIDE));
        let (y0, y1) = ((py - h - 1.0).max(0.0) as usize, ((py + h + 2.0) as usize).min(SIDE));
        for y in y0..y1 {
            for x in x0..x1 {
                let (dx, dy) = (x as f32 + 0.5 - px, y as f32 + 0.5 - py);
                let cover = ((h * h - dx * dx - dy * dy) / (2.0 * h) + 0.5).clamp(0.0, 1.0);
                let v = (cover * 255.0) as u8;
                if v > mask[y * SIDE + x] {
                    mask[y * SIDE + x] = v;
                }
            }
        }
    }
    mask
}

/// A soft version of `src`: two box blurs of `radius` in both directions.
fn blur(src: &[u8], radius: usize) -> Vec<u8> {
    let pass = |from: &[u8], horizontal: bool| -> Vec<u8> {
        let mut out = vec![0u8; SIDE * SIDE];
        let width = 2 * radius + 1;
        for line in 0..SIDE {
            let at = |i: usize| if horizontal { line * SIDE + i } else { i * SIDE + line };
            let mut sum: u32 = (0..=radius).map(|i| u32::from(from[at(i)])).sum();
            for i in 0..SIDE {
                out[at(i)] = (sum / width as u32) as u8;
                if i + radius + 1 < SIDE {
                    sum += u32::from(from[at(i + radius + 1)]);
                }
                if i >= radius {
                    sum -= u32::from(from[at(i - radius)]);
                }
            }
        }
        out
    };
    let a = pass(&pass(src, true), false);
    pass(&pass(&a, true), false)
}

/// `dst` towards `src` by `a / 32` (`a` from 0 to 32), for RGB565: the three color fields are
/// spread apart in one 32-bit word, so one multiplication mixes all of them.
#[inline]
fn blend32(dst: u16, src: u16, a: u32) -> u16 {
    const MASK: u32 = 0x07E0_F81F;
    let d = (u32::from(dst) | u32::from(dst) << 16) & MASK;
    let s = (u32::from(src) | u32::from(src) << 16) & MASK;
    let r = (d.wrapping_add(s.wrapping_sub(d).wrapping_mul(a) >> 5)) & MASK;
    (r | r >> 16) as u16
}

fn mix_rgb(a: (u8, u8, u8), b: (u8, u8, u8), t: u8) -> u16 {
    let m = |x: u8, y: u8| ((u16::from(x) * (255 - u16::from(t)) + u16::from(y) * u16::from(t)) / 255) as u8;
    rgb565(m(a.0, b.0), m(a.1, b.1), m(a.2, b.2))
}

pub struct LoadingScreen {
    mask: Vec<u8>,
    halo: Vec<u8>,
    /// The marble under the rune square.
    base: Vec<u16>,
    /// The square as drawn now.
    frame: Vec<u16>,
}

impl Default for LoadingScreen {
    fn default() -> Self {
        Self::new()
    }
}

impl LoadingScreen {
    /// The square around the rune; the pulse changes nothing outside it.
    pub const BOX: Rect = Rect::new(BOX_X, BOX_Y, SIDE as i32, SIDE as i32);

    pub fn new() -> Self {
        let mask = rune_mask();
        let halo = blur(&mask, 10);
        let mut base = vec![0u16; SIDE * SIDE];
        for y in 0..SIDE {
            for x in 0..SIDE {
                base[y * SIDE + x] = marble(BOX_X + x as i32, BOX_Y + y as i32);
            }
        }
        Self { mask, halo, base, frame: vec![0u16; SIDE * SIDE] }
    }

    /// The marble over the whole panel (inside the clip rectangle, if one is set).
    pub fn draw_background(&self, fb: &mut Framebuffer) {
        let mut row = vec![0u16; W];
        for y in 0..H {
            for (x, p) in row.iter_mut().enumerate() {
                *p = marble(x as i32, y as i32);
            }
            fb.copy_opaque(&row, W, 1, 0, y as i32);
        }
    }

    /// The marble inside the rectangle `r` only (to wipe something drawn over it).
    pub fn draw_background_in(&self, fb: &mut Framebuffer, r: Rect) {
        let (x0, x1) = (r.x.max(0), (r.x + r.w).min(W as i32));
        let (y0, y1) = (r.y.max(0), (r.y + r.h).min(H as i32));
        if x0 >= x1 {
            return;
        }
        let mut row = vec![0u16; (x1 - x0) as usize];
        for y in y0..y1 {
            for (i, p) in row.iter_mut().enumerate() {
                *p = marble(x0 + i as i32, y);
            }
            fb.copy_opaque(&row, row.len(), 1, x0, y);
        }
    }

    /// The rune and its glow at the time `now_ms`, over the marble, inside [`Self::BOX`].
    pub fn draw_rune(&mut self, fb: &mut Framebuffer, now_ms: u64) {
        let s = pulse(now_ms);
        let rune = mix_rgb(RUNE_DARK, RUNE_LIGHT, s);
        let glow = rgb565(GLOW.0, GLOW.1, GLOW.2);
        // the glow gets stronger with the pulse as well (in steps of 1/32)
        let glow_gain = 50 + u32::from(s) * 110 / 255;
        for i in 0..SIDE * SIDE {
            let (m, h) = (self.mask[i], self.halo[i]);
            let mut p = self.base[i];
            if h > 0 {
                p = blend32(p, glow, u32::from(h) * glow_gain / 2040);
            }
            if m > 0 {
                p = blend32(p, rune, (u32::from(m) + 4) / 8);
            }
            self.frame[i] = p;
        }
        fb.copy_opaque(&self.frame, SIDE, SIDE, BOX_X, BOX_Y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luma(p: u16) -> u32 {
        let (r, g, b) = (u32::from(p >> 11) * 255 / 31, u32::from((p >> 5) & 63) * 255 / 63, u32::from(p & 31) * 255 / 31);
        (r * 30 + g * 59 + b * 11) / 100
    }

    #[test]
    fn sine_and_cosine_are_accurate_enough_for_drawing() {
        let mut a = 0.0f32;
        while a < 20.0 {
            let (s, c) = sin_cos(a);
            assert!((s - a.sin()).abs() < 1e-3 && (c - a.cos()).abs() < 1e-3, "angle {a}");
            a += 0.013;
        }
    }

    #[test]
    fn the_quick_blend_mixes_like_the_exact_one_within_a_rounding_step() {
        use murlocgotchi_hw_drivers::sprite::blend565;
        let colors = [0x0000u16, 0xFFFF, 0xF800, 0x07E0, 0x001F, 0x8410, 0x1234, 0xABCD];
        for &d in &colors {
            for &s in &colors {
                assert_eq!(blend32(d, s, 0), d);
                assert_eq!(blend32(d, s, 32), s);
                for a in 0..=32u32 {
                    let (q, e) = (blend32(d, s, a), blend565(d, s, (a * 255 / 32) as u8));
                    let diff = |x: u16, y: u16, sh: u32, m: u16| ((x >> sh) & m).abs_diff((y >> sh) & m);
                    assert!(diff(q, e, 11, 31) <= 1 && diff(q, e, 5, 63) <= 2 && diff(q, e, 0, 31) <= 1, "{d:04x} {s:04x} a={a}: {q:04x} vs {e:04x}");
                }
            }
        }
    }

    #[test]
    fn the_pulse_goes_from_dark_to_bright_and_back_and_repeats() {
        assert_eq!(pulse(0), 0);
        assert_eq!(pulse(PULSE_MS / 2), 255);
        assert!(pulse(PULSE_MS / 4) > 100 && pulse(PULSE_MS / 4) < 155, "halfway up is about half");
        for t in (0..PULSE_MS).step_by(37) {
            assert_eq!(pulse(t), pulse(t + PULSE_MS), "at {t}");
        }
        // smooth: neighbouring milliseconds differ by little
        for t in 0..PULSE_MS {
            assert!(pulse(t).abs_diff(pulse(t + 1)) <= 1, "at {t}");
        }
    }

    #[test]
    fn the_marble_is_white_with_a_few_dark_speckles() {
        let (mut dark, mut total, mut sum) = (0u32, 0u32, 0u64);
        for y in (0..H as i32).step_by(2) {
            for x in (0..W as i32).step_by(2) {
                let l = luma(marble(x, y));
                total += 1;
                sum += u64::from(l);
                if l < 170 {
                    dark += 1;
                }
            }
        }
        let share = f64::from(dark) / f64::from(total);
        assert!((0.002..0.02).contains(&share), "speckle share {share}");
        assert!(sum / u64::from(total) > 200, "the average marble is bright");
    }

    #[test]
    fn the_rune_is_a_spiral_in_the_middle_that_stays_inside_the_round_panel() {
        let s = LoadingScreen::new();
        let covered = s.mask.iter().filter(|&&m| m > 128).count();
        let share = covered as f64 / (SIDE * SIDE) as f64;
        assert!((0.15..0.40).contains(&share), "the rune covers {share} of its square");
        // everything with glow lies inside the circle of the panel, with room to spare
        let c = W as i32 / 2;
        for y in 0..SIDE {
            for x in 0..SIDE {
                if s.halo[y * SIDE + x] > 0 || s.mask[y * SIDE + x] > 0 {
                    let (dx, dy) = (BOX_X + x as i32 - c, BOX_Y + y as i32 - c);
                    assert!(dx * dx + dy * dy < 150 * 150, "({x}, {y}) is far from the middle");
                }
            }
        }
        // a spiral, not a ring or a disc: a ray from the middle outward crosses the ribbon, and
        // the very middle (inside the inner tip) is not all ribbon
        let mid = SIDE / 2;
        assert!(s.mask[mid * SIDE + mid] < 128 || s.mask[(mid - 3) * SIDE + mid] < 128, "the middle has a hollow");
    }

    #[test]
    fn the_rune_gets_a_little_brighter_and_dimmer_again() {
        let mut s = LoadingScreen::new();
        let mean_rune = |s: &mut LoadingScreen, t: u64| {
            let mut fb = Framebuffer::new(false);
            s.draw_rune(&mut fb, t);
            let (mut sum, mut n) = (0u64, 0u64);
            for y in 0..SIDE {
                for x in 0..SIDE {
                    if s.mask[y * SIDE + x] == 255 {
                        sum += u64::from(luma(fb.get(BOX_X + x as i32, BOX_Y + y as i32)));
                        n += 1;
                    }
                }
            }
            sum / n
        };
        let dark = mean_rune(&mut s, 0);
        let bright = mean_rune(&mut s, PULSE_MS / 2);
        assert!(bright > dark * 112 / 100, "visibly brighter: {dark} to {bright}");
        assert!(bright < dark * 160 / 100, "but only slightly: {dark} to {bright}");
        assert_eq!(mean_rune(&mut s, PULSE_MS), dark, "and dark again");
    }

    #[test]
    fn the_rune_is_blue_and_the_background_white() {
        let mut s = LoadingScreen::new();
        let mut fb = Framebuffer::new(false);
        s.draw_background(&mut fb);
        s.draw_rune(&mut fb, PULSE_MS / 2);
        let corner = fb.get(60, 120);
        assert!(luma(corner) > 190, "the background is white");
        let i = s.mask.iter().position(|&m| m == 255).unwrap();
        let p = fb.get(BOX_X + (i % SIDE) as i32, BOX_Y + (i / SIDE) as i32);
        let (r, b) = (p >> 11, p & 31);
        assert!(b > r * 3 / 2 && luma(p) < 190, "the rune is blue");
    }

    #[test]
    fn the_pulse_changes_only_the_square_around_the_rune() {
        let mut s = LoadingScreen::new();
        let (mut a, mut b) = (Framebuffer::new(false), Framebuffer::new(false));
        s.draw_background(&mut a);
        s.draw_background(&mut b);
        s.draw_rune(&mut a, 0);
        s.draw_rune(&mut b, PULSE_MS / 2);
        let r = LoadingScreen::BOX;
        for y in 0..H as i32 {
            for x in 0..W as i32 {
                let inside = x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h;
                if !inside {
                    assert_eq!(a.get(x, y), b.get(x, y), "({x}, {y})");
                }
            }
        }
    }
}
