//! A tiny software canvas for the placeholder art: shapes are given as "is this point inside"
//! functions and drawn with 3x3 supersampling for smooth edges.

pub type Rgb = [f32; 3];

pub fn rgb(r: u8, g: u8, b: u8) -> Rgb {
    [f32::from(r), f32::from(g), f32::from(b)]
}

/// Mix two colors, `t` = 0 gives `a`, 1 gives `b`.
pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

pub fn to_565(c: Rgb) -> u16 {
    let q = |v: f32| v.round().clamp(0.0, 255.0) as u16;
    ((q(c[0]) >> 3) << 11) | ((q(c[1]) >> 2) << 5) | (q(c[2]) >> 3)
}

/// Colors with an alpha in 0..1 (not premultiplied).
#[derive(Clone)]
pub struct Canvas {
    pub w: usize,
    pub h: usize,
    px: Vec<[f32; 4]>,
}

impl Canvas {
    /// Fully transparent.
    pub fn new(w: usize, h: usize) -> Self {
        Self { w, h, px: vec![[0.0; 4]; w * h] }
    }

    pub fn filled(w: usize, h: usize, c: Rgb) -> Self {
        Self { w, h, px: vec![[c[0], c[1], c[2], 1.0]; w * h] }
    }

    pub fn get(&self, x: usize, y: usize) -> [f32; 4] {
        self.px[y * self.w + x]
    }

    /// Put `c` with opacity `a` over the pixel.
    fn over(&mut self, x: usize, y: usize, c: Rgb, a: f32) {
        if a <= 0.0 {
            return;
        }
        let d = &mut self.px[y * self.w + x];
        let out_a = a + d[3] * (1.0 - a);
        for k in 0..3 {
            d[k] = (c[k] * a + d[k] * d[3] * (1.0 - a)) / out_a;
        }
        d[3] = out_a;
    }

    /// Draw the shape `inside` in color `c` with opacity `alpha`. `bbox` = (x0, y0, x1, y1) is
    /// where the shape can be; only that area is tested.
    pub fn shape<F: Fn(f32, f32) -> bool>(&mut self, bbox: (f32, f32, f32, f32), inside: F, c: Rgb, alpha: f32) {
        let x0 = bbox.0.floor().max(0.0) as usize;
        let y0 = bbox.1.floor().max(0.0) as usize;
        let x1 = (bbox.2.ceil().max(0.0) as usize).min(self.w);
        let y1 = (bbox.3.ceil().max(0.0) as usize).min(self.h);
        for y in y0..y1 {
            for x in x0..x1 {
                let mut hits = 0;
                for j in 0..3 {
                    for i in 0..3 {
                        let sx = x as f32 + (i as f32 + 0.5) / 3.0;
                        let sy = y as f32 + (j as f32 + 0.5) / 3.0;
                        if inside(sx, sy) {
                            hits += 1;
                        }
                    }
                }
                if hits > 0 {
                    self.over(x, y, c, alpha * hits as f32 / 9.0);
                }
            }
        }
    }

    pub fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, c: Rgb, alpha: f32) {
        let (rx, ry) = (rx.max(0.01), ry.max(0.01));
        self.shape(
            (cx - rx - 1.0, cy - ry - 1.0, cx + rx + 1.0, cy + ry + 1.0),
            move |x, y| ((x - cx) / rx).powi(2) + ((y - cy) / ry).powi(2) <= 1.0,
            c,
            alpha,
        );
    }

    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, c: Rgb) {
        self.ellipse(cx, cy, r, r, c, 1.0);
    }

    pub fn rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: Rgb) {
        self.shape((x0 - 1.0, y0 - 1.0, x1 + 1.0, y1 + 1.0), move |x, y| x >= x0 && x <= x1 && y >= y0 && y <= y1, c, 1.0);
    }

    /// A line with round ends and a thickness of `2 * r`.
    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, r: f32, c: Rgb) {
        let (dx, dy) = (x1 - x0, y1 - y0);
        let len2 = (dx * dx + dy * dy).max(1e-6);
        self.shape(
            (x0.min(x1) - r - 1.0, y0.min(y1) - r - 1.0, x0.max(x1) + r + 1.0, y0.max(y1) + r + 1.0),
            move |x, y| {
                let t = (((x - x0) * dx + (y - y0) * dy) / len2).clamp(0.0, 1.0);
                let (px, py) = (x0 + t * dx, y0 + t * dy);
                (x - px).powi(2) + (y - py).powi(2) <= r * r
            },
            c,
            1.0,
        );
    }

    /// A filled polygon (any simple outline, even-odd rule).
    pub fn polygon(&mut self, pts: &[(f32, f32)], c: Rgb) {
        self.polygon_alpha(pts, c, 1.0);
    }

    pub fn polygon_alpha(&mut self, pts: &[(f32, f32)], c: Rgb, alpha: f32) {
        let pts: Vec<(f32, f32)> = pts.to_vec();
        let bbox = pts.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |b, p| {
            (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1))
        });
        self.shape(
            (bbox.0 - 1.0, bbox.1 - 1.0, bbox.2 + 1.0, bbox.3 + 1.0),
            move |x, y| {
                let mut inside = false;
                let mut j = pts.len() - 1;
                for i in 0..pts.len() {
                    let (xi, yi) = pts[i];
                    let (xj, yj) = pts[j];
                    if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
                        inside = !inside;
                    }
                    j = i;
                }
                inside
            },
            c,
            alpha,
        );
    }

    /// Fill rows `y0..y1` with a vertical gradient from `top` to `bottom`.
    pub fn gradient(&mut self, y0: usize, y1: usize, top: Rgb, bottom: Rgb) {
        let span = (y1 - y0).max(1) as f32;
        for y in y0..y1.min(self.h) {
            let c = mix(top, bottom, (y - y0) as f32 / span);
            for x in 0..self.w {
                self.px[y * self.w + x] = [c[0], c[1], c[2], 1.0];
            }
        }
    }

    /// Native RGB565 pixels and 8-bit alpha (transparent pixels get color 0).
    pub fn to_frame(&self) -> (Vec<u16>, Vec<u8>) {
        let mut pixels = Vec::with_capacity(self.px.len());
        let mut alpha = Vec::with_capacity(self.px.len());
        for p in &self.px {
            let a = (p[3] * 255.0).round().clamp(0.0, 255.0) as u8;
            alpha.push(a);
            pixels.push(if a == 0 { 0 } else { to_565([p[0], p[1], p[2]]) });
        }
        (pixels, alpha)
    }

    /// Plain 8-bit RGB over a background color (for previews).
    pub fn to_rgb_over(&self, back: Rgb) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.px.len() * 3);
        for p in &self.px {
            for k in 0..3 {
                out.push((p[k] * p[3] + back[k] * (1.0 - p[3])).round().clamp(0.0, 255.0) as u8);
            }
        }
        out
    }

    /// Shrink by an integer factor (box filter), for preview sheets.
    pub fn shrunk(&self, f: usize) -> Canvas {
        let (w, h) = (self.w / f, self.h / f);
        let mut out = Canvas::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let mut acc = [0.0f32; 4];
                for j in 0..f {
                    for i in 0..f {
                        let p = self.px[(y * f + j) * self.w + x * f + i];
                        acc[0] += p[0] * p[3];
                        acc[1] += p[1] * p[3];
                        acc[2] += p[2] * p[3];
                        acc[3] += p[3];
                    }
                }
                let n = (f * f) as f32;
                let a = acc[3] / n;
                out.px[y * w + x] = if acc[3] > 0.0 { [acc[0] / acc[3], acc[1] / acc[3], acc[2] / acc[3], a] } else { [0.0; 4] };
            }
        }
        out
    }

    /// Copy `other` onto this canvas at (x, y) with normal alpha blending.
    pub fn paste(&mut self, other: &Canvas, x: usize, y: usize) {
        for j in 0..other.h {
            for i in 0..other.w {
                if x + i < self.w && y + j < self.h {
                    let p = other.px[j * other.w + i];
                    self.over(x + i, y + j, [p[0], p[1], p[2]], p[3]);
                }
            }
        }
    }
}

/// A small deterministic random source for the art (stars, spots), so every run is identical.
pub struct Lcg(pub u32);

impl Lcg {
    pub fn next_u32(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.0 >> 8
    }

    /// 0.0 to 1.0.
    pub fn unit(&mut self) -> f32 {
        (self.next_u32() & 0xFFFF) as f32 / 65535.0
    }
}
