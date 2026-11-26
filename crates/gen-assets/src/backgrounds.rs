//! The 12 placeholder backgrounds: six areas, each by day and by night, 466 x 466 (the panel).
//! Simple shapes only, nothing taken from any game.
use crate::canvas::{mix, rgb, Canvas, Lcg, Rgb};

pub const SIZE: usize = 466;
const HORIZON: f32 = 330.0;

/// Colors of one area by day.
struct Palette {
    sky_top: Rgb,
    sky_bottom: Rgb,
    ground_top: Rgb,
    ground_bottom: Rgb,
    far: Rgb,
}

fn palette(area: u8) -> Palette {
    match area {
        0 => Palette {
            sky_top: rgb(95, 160, 235),
            sky_bottom: rgb(190, 225, 245),
            ground_top: rgb(110, 175, 80),
            ground_bottom: rgb(60, 120, 50),
            far: rgb(70, 130, 90),
        },
        1 => Palette {
            sky_top: rgb(150, 185, 225),
            sky_bottom: rgb(225, 238, 250),
            ground_top: rgb(245, 248, 252),
            ground_bottom: rgb(200, 215, 235),
            far: rgb(160, 180, 210),
        },
        2 => Palette {
            sky_top: rgb(120, 90, 190),
            sky_bottom: rgb(225, 170, 220),
            ground_top: rgb(120, 150, 90),
            ground_bottom: rgb(70, 95, 70),
            far: rgb(100, 80, 150),
        },
        3 => Palette {
            sky_top: rgb(235, 140, 80),
            sky_bottom: rgb(250, 215, 150),
            ground_top: rgb(205, 100, 60),
            ground_bottom: rgb(140, 60, 40),
            far: rgb(175, 85, 60),
        },
        4 => Palette {
            sky_top: rgb(90, 160, 225),
            sky_bottom: rgb(200, 230, 240),
            ground_top: rgb(190, 205, 100),
            ground_bottom: rgb(130, 150, 70),
            far: rgb(170, 130, 90),
        },
        _ => Palette {
            sky_top: rgb(90, 100, 100),
            sky_bottom: rgb(165, 175, 160),
            ground_top: rgb(85, 95, 70),
            ground_bottom: rgb(40, 45, 35),
            far: rgb(65, 70, 65),
        },
    }
}

/// The same color as seen at night: darker and bluer.
fn night(c: Rgb) -> Rgb {
    [c[0] * 0.22, c[1] * 0.28, c[2] * 0.5 + 12.0]
}

/// Where the sun or moon sits; area 2 has big trees on the right, so it moves to the middle.
fn moon_position(area: u8) -> (f32, f32) {
    if area == 2 {
        (225.0, 70.0)
    } else {
        (360.0, 90.0)
    }
}

pub fn generate(area: u8, is_night: bool) -> Canvas {
    let p = palette(area);
    let tone = |c: Rgb| if is_night { night(c) } else { c };
    let mut cv = Canvas::new(SIZE, SIZE);
    cv.gradient(0, HORIZON as usize, tone(p.sky_top), tone(p.sky_bottom));
    cv.gradient(HORIZON as usize, SIZE, tone(p.ground_top), tone(p.ground_bottom));

    if is_night {
        let mut r = Lcg(1000 + u32::from(area));
        for _ in 0..70 {
            let (x, y) = (r.unit() * SIZE as f32, r.unit() * 230.0);
            let s = 0.8 + r.unit() * 1.4;
            cv.circle(x, y, s, rgb(235, 240, 255));
        }
        // a crescent: a pale disc with a sky-colored disc over it
        let (mx, my) = moon_position(area);
        cv.circle(mx, my, 34.0, rgb(240, 240, 215));
        cv.circle(mx + 16.0, my - 8.0, 30.0, mix(night(p.sky_top), night(p.sky_bottom), 0.2));
    } else if area != 5 {
        let (sx, sy) = moon_position(area);
        cv.circle(sx + 10.0, sy - 5.0, 32.0, rgb(255, 235, 140));
        cv.circle(sx + 10.0, sy - 5.0, 24.0, rgb(255, 245, 190));
    }

    // far hills
    cv.ellipse(110.0, HORIZON + 8.0, 190.0, 60.0, tone(p.far), 1.0);
    cv.ellipse(360.0, HORIZON + 14.0, 210.0, 52.0, mix(tone(p.far), tone(p.ground_top), 0.35), 1.0);
    cv.gradient_below_horizon(&p, is_night);

    match area {
        0 => forest(&mut cv, is_night),
        1 => snow(&mut cv, is_night),
        2 => violet_wood(&mut cv, is_night),
        3 => desert(&mut cv, is_night),
        4 => plains(&mut cv, is_night),
        _ => gloom(&mut cv, is_night),
    }
    cv
}

impl Canvas {
    /// Redraw the ground below the hills so the hills sit behind it.
    fn gradient_below_horizon(&mut self, p: &Palette, is_night: bool) {
        let tone = |c: Rgb| if is_night { night(c) } else { c };
        let y0 = HORIZON as usize + 14;
        // keep the ground colors continuous with the gradient above
        let top = mix(tone(p.ground_top), tone(p.ground_bottom), 14.0 / (SIZE as f32 - HORIZON));
        self.gradient(y0, SIZE, top, tone(p.ground_bottom));
    }
}

fn tint(c: Rgb, is_night: bool) -> Rgb {
    if is_night {
        night(c)
    } else {
        c
    }
}

fn pine(cv: &mut Canvas, x: f32, base: f32, h: f32, body: Rgb, trunk: Rgb) {
    let w = h * 0.38;
    cv.rect(x - h * 0.05, base - h * 0.18, x + h * 0.05, base, trunk);
    for k in 0..3 {
        let top = base - h + k as f32 * h * 0.22;
        let bottom = base - h * 0.15 - (2 - k) as f32 * h * 0.2;
        let half = w * (0.55 + 0.22 * k as f32);
        cv.polygon(&[(x, top), (x + half, bottom), (x - half, bottom)], body);
    }
}

fn forest(cv: &mut Canvas, n: bool) {
    let trunk = tint(rgb(100, 70, 40), n);
    let green = tint(rgb(40, 110, 55), n);
    for (x, base, h) in [(60.0, 380.0, 130.0), (130.0, 410.0, 90.0), (370.0, 395.0, 120.0), (430.0, 425.0, 95.0), (300.0, 360.0, 70.0)] {
        pine(cv, x, base, h, green, trunk);
    }
    // a path
    cv.polygon(&[(205.0, 466.0), (275.0, 466.0), (250.0, 350.0), (230.0, 350.0)], tint(rgb(190, 160, 100), n));
}

fn snow(cv: &mut Canvas, n: bool) {
    // big mountains with white caps behind, small snowy pines in front
    let rock = tint(rgb(110, 125, 150), n);
    let cap = tint(rgb(250, 252, 255), n);
    for (x, h, w) in [(120.0, 190.0, 150.0), (330.0, 230.0, 190.0)] {
        let base = HORIZON + 10.0;
        cv.polygon(&[(x - w, base), (x, base - h), (x + w, base)], rock);
        cv.polygon(&[(x - w * 0.32, base - h * 0.68), (x, base - h), (x + w * 0.32, base - h * 0.68), (x + w * 0.12, base - h * 0.6), (x - w * 0.1, base - h * 0.7)], cap);
    }
    for (x, base, h) in [(70.0, 400.0, 90.0), (400.0, 410.0, 100.0), (330.0, 440.0, 70.0)] {
        pine(cv, x, base, h, tint(rgb(70, 110, 100), n), tint(rgb(90, 70, 60), n));
        cv.polygon(&[(x, base - h), (x + h * 0.14, base - h * 0.72), (x - h * 0.14, base - h * 0.72)], cap);
    }
}

fn violet_wood(cv: &mut Canvas, n: bool) {
    let bark = tint(rgb(120, 80, 130), n);
    let leaf = tint(rgb(180, 110, 190), n);
    let glow = tint(rgb(230, 170, 240), n);
    for (x, w, top) in [(70.0, 34.0, 60.0), (400.0, 40.0, 40.0), (320.0, 22.0, 150.0)] {
        cv.rect(x - w / 2.0, top, x + w / 2.0, 440.0, bark);
        cv.ellipse(x, top, w * 2.4, 55.0, leaf, 1.0);
        cv.ellipse(x - w * 0.8, top - 10.0, w * 1.4, 36.0, glow, 0.85);
    }
    let mut r = Lcg(77);
    for _ in 0..14 {
        cv.circle(40.0 + r.unit() * 390.0, 360.0 + r.unit() * 90.0, 3.0, tint(rgb(250, 230, 120), n));
    }
}

fn desert(cv: &mut Canvas, n: bool) {
    let rock = tint(rgb(150, 70, 50), n);
    let rock_hi = tint(rgb(190, 100, 70), n);
    cv.ellipse(90.0, 395.0, 70.0, 40.0, rock, 1.0);
    cv.ellipse(80.0, 385.0, 50.0, 26.0, rock_hi, 1.0);
    cv.ellipse(390.0, 410.0, 85.0, 48.0, rock, 1.0);
    cv.ellipse(380.0, 398.0, 60.0, 30.0, rock_hi, 1.0);
    // thorny plants
    let thorn = tint(rgb(110, 90, 50), n);
    for (x, base) in [(210.0, 420.0), (260.0, 440.0), (300.0, 400.0)] {
        for k in 0..5 {
            let dx = (k as f32 - 2.0) * 9.0;
            cv.polygon(&[(x + dx, base - 38.0 + dx.abs() * 0.7), (x + dx - 5.0, base), (x + dx + 5.0, base)], thorn);
        }
    }
}

fn plains(cv: &mut Canvas, n: bool) {
    // mesas in the distance, a tent shape in front
    let mesa = tint(rgb(190, 140, 95), n);
    let mesa_dark = tint(rgb(150, 105, 70), n);
    for (x, w, h) in [(80.0, 75.0, 110.0), (360.0, 95.0, 135.0)] {
        let base = HORIZON + 12.0;
        cv.polygon(&[(x - w, base), (x - w * 0.8, base - h), (x + w * 0.8, base - h), (x + w, base)], mesa);
        cv.polygon(&[(x + w * 0.3, base - h), (x + w * 0.8, base - h), (x + w, base), (x + w * 0.45, base)], mesa_dark);
    }
    let hide = tint(rgb(235, 215, 170), n);
    cv.polygon(&[(150.0, 440.0), (215.0, 440.0), (183.0, 360.0)], hide);
    cv.polygon(&[(183.0, 360.0), (172.0, 440.0), (194.0, 440.0)], tint(rgb(70, 50, 40), n));
    cv.line(183.0, 360.0, 168.0, 335.0, 2.0, tint(rgb(110, 80, 50), n));
    cv.line(183.0, 360.0, 198.0, 335.0, 2.0, tint(rgb(110, 80, 50), n));
}

fn gloom(cv: &mut Canvas, n: bool) {
    // bare trees, crooked gravestones, drifting fog
    let wood = tint(rgb(60, 50, 45), n);
    for (x, base, h) in [(80.0, 410.0, 140.0), (390.0, 420.0, 160.0), (300.0, 375.0, 90.0)] {
        cv.line(x, base, x, base - h, h * 0.035, wood);
        cv.line(x, base - h * 0.6, x - h * 0.28, base - h * 0.85, h * 0.02, wood);
        cv.line(x, base - h * 0.7, x + h * 0.3, base - h * 0.95, h * 0.02, wood);
        cv.line(x, base - h * 0.4, x + h * 0.2, base - h * 0.6, h * 0.018, wood);
    }
    let stone = tint(rgb(130, 135, 130), n);
    for (x, base, w, h) in [(160.0, 440.0, 30.0, 46.0), (215.0, 425.0, 26.0, 40.0), (250.0, 448.0, 34.0, 52.0)] {
        cv.rect(x - w / 2.0, base - h, x + w / 2.0, base, stone);
        cv.ellipse(x, base - h, w / 2.0, w / 2.0, stone, 1.0);
    }
    let fog = tint(rgb(190, 195, 185), n);
    cv.ellipse(120.0, 400.0, 150.0, 22.0, fog, 0.28);
    cv.ellipse(340.0, 435.0, 170.0, 26.0, fog, 0.25);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_background_is_opaque_and_full_size() {
        for area in 0..6 {
            for night in [false, true] {
                let cv = generate(area, night);
                assert_eq!((cv.w, cv.h), (SIZE, SIZE));
                assert!(cv.to_frame().1.iter().all(|&a| a == 255), "area {area} night {night}");
            }
        }
    }

    #[test]
    fn night_is_darker_than_day_for_every_area() {
        let mean = |c: &Canvas| c.to_rgb_over([0.0; 3]).iter().map(|&v| u64::from(v)).sum::<u64>() / (SIZE * SIZE * 3) as u64;
        for area in 0..6 {
            assert!(mean(&generate(area, true)) < mean(&generate(area, false)), "area {area}");
        }
    }

    #[test]
    fn the_areas_look_different_from_each_other() {
        let imgs: Vec<_> = (0..6).map(|a| generate(a, false).to_frame().0).collect();
        for i in 0..6 {
            for j in i + 1..6 {
                assert_ne!(imgs[i], imgs[j], "areas {i} and {j}");
            }
        }
    }

    #[test]
    fn drawing_is_deterministic() {
        assert_eq!(generate(2, true).to_frame().0, generate(2, true).to_frame().0);
    }
}
