//! The placeholder creature: a round fish-frog made of simple shapes (own artwork), as a baby and
//! as an adult, in the six skin colors of the game, with its animations; plus the egg and the poop.
use crate::canvas::{mix, rgb, Canvas, Rgb};

pub const SIZE: usize = 240;
const GROUND: f32 = 218.0;

/// One set of pictures per skin the game can hatch (the same count as the game logic).
pub const SKIN_COUNT: u8 = murlocgotchi_core::values::SKIN_COUNT;

#[derive(Clone, Copy)]
pub struct Look {
    pub adult: bool,
    pub skin: u8,
}

/// Everything that changes from frame to frame.
#[derive(Clone, Copy)]
pub struct Pose {
    /// Height above the ground in pixels.
    pub dy: f32,
    /// Body height factor (1 = normal, below 1 = squashed).
    pub squash: f32,
    /// 0 = mouth closed, 1 = wide open.
    pub mouth_open: f32,
    /// Corner curve of the closed mouth: positive smiles, negative frowns.
    pub mouth_curve: f32,
    /// 0 = eyes closed, 1 = open.
    pub eyes_open: f32,
    /// Sad eyebrows, 0 to 1.
    pub brow: f32,
    /// Arms from down (0) to raised (1).
    pub arms_up: f32,
    pub tear: bool,
    /// Number of Z letters above the head (0 to 3).
    pub zzz: u8,
    /// Size factor on top of the baby/adult size.
    pub size: f32,
    /// Sideways shift of the whole creature in pixels (swaying).
    pub dx: f32,
    /// Stunned: crossed-out eyes.
    pub dazed: bool,
}

impl Default for Pose {
    fn default() -> Self {
        Pose {
            dy: 0.0,
            squash: 1.0,
            mouth_open: 0.0,
            mouth_curve: 0.5,
            eyes_open: 1.0,
            brow: 0.0,
            arms_up: 0.0,
            tear: false,
            zzz: 0,
            size: 1.0,
            dx: 0.0,
            dazed: false,
        }
    }
}

struct Skin {
    body: Rgb,
    belly: Rgb,
    fin: Rgb,
}

/// The colors of a skin. The numbers follow the game: baby blue, green, orange, pink, purple,
/// white; grown-up blue, green, orange, purple, dark purple, white (so skins 3 and 4 differ
/// between the stages, as in the retail game).
fn skin(i: u8, adult: bool) -> Skin {
    let (body, belly, fin) = match (i, adult) {
        (0, _) => (rgb(70, 160, 215), rgb(190, 228, 245), rgb(40, 100, 160)),
        (1, _) => (rgb(120, 190, 85), rgb(225, 240, 175), rgb(70, 130, 50)),
        (2, _) => (rgb(238, 150, 55), rgb(252, 220, 165), rgb(180, 90, 25)),
        (3, false) => (rgb(240, 130, 170), rgb(252, 215, 228), rgb(190, 70, 115)),
        (3, true) => (rgb(165, 105, 200), rgb(228, 205, 240), rgb(110, 60, 150)),
        (4, false) => (rgb(165, 105, 200), rgb(228, 205, 240), rgb(110, 60, 150)),
        (4, true) => (rgb(95, 55, 130), rgb(190, 165, 215), rgb(55, 28, 85)),
        _ => (rgb(235, 235, 240), rgb(252, 252, 255), rgb(160, 165, 180)),
    };
    Skin { body, belly, fin }
}

const INK: Rgb = [35.0, 30.0, 45.0];

pub fn draw(look: Look, pose: Pose) -> Canvas {
    let mut cv = Canvas::new(SIZE, SIZE);
    draw_into(&mut cv, look, pose);
    cv
}

fn draw_into(cv: &mut Canvas, look: Look, pose: Pose) {
    let sk = skin(look.skin, look.adult);
    let s = if look.adult { 1.0 } else { 0.78 } * pose.size;
    let bw = 56.0 * s;
    let bh = if look.adult { 66.0 } else { 58.0 } * s * pose.squash;
    let base_h = if look.adult { 66.0 } else { 58.0 } * s;
    let bottom = GROUND - 12.0 * s - pose.dy;
    let cy = bottom - bh;
    let top = cy - bh;
    let cx = 120.0 + pose.dx;

    // shadow on the ground, smaller while jumping
    let shadow = (1.0 - pose.dy / 120.0).clamp(0.5, 1.0);
    cv.ellipse(cx, GROUND, 58.0 * s * shadow, 9.0 * s * shadow, rgb(0, 0, 0), 0.22);

    // crest
    if look.adult {
        let pts = [
            (cx - 34.0 * s, top + 16.0 * s),
            (cx - 27.0 * s, top - 22.0 * s),
            (cx - 12.0 * s, top + 2.0 * s),
            (cx, top - 32.0 * s),
            (cx + 12.0 * s, top + 2.0 * s),
            (cx + 27.0 * s, top - 22.0 * s),
            (cx + 34.0 * s, top + 16.0 * s),
        ];
        cv.polygon(&pts, sk.fin);
    } else {
        cv.polygon(&[(cx - 15.0 * s, top + 10.0 * s), (cx, top - 28.0 * s), (cx + 15.0 * s, top + 10.0 * s)], sk.fin);
    }

    // feet
    for sx in [-1.0f32, 1.0] {
        cv.ellipse(cx + sx * bw * 0.46, bottom - 2.0 * s, 21.0 * s, 10.0 * s, sk.fin, 1.0);
    }

    // arms (behind the body edge, in front of nothing else)
    let up = pose.arms_up.clamp(0.0, 1.0);
    for sx in [-1.0f32, 1.0] {
        let shoulder = (cx + sx * bw * 0.9, cy + bh * 0.05);
        let down = (cx + sx * (bw + 12.0 * s), cy + bh * 0.58);
        let high = (cx + sx * (bw + 24.0 * s), cy - bh * 0.7);
        let hand = (down.0 + (high.0 - down.0) * up, down.1 + (high.1 - down.1) * up);
        cv.line(shoulder.0, shoulder.1, hand.0, hand.1, 8.0 * s, sk.body);
        cv.circle(hand.0, hand.1, 9.5 * s, sk.body);
    }

    // body and belly
    cv.ellipse(cx, cy, bw, bh, sk.body, 1.0);
    cv.ellipse(cx, cy + base_h * 0.28, bw * 0.66, bh * 0.6, sk.belly, 1.0);
    if look.adult {
        for (dx, dy) in [(-22.0, 6.0), (18.0, -2.0), (-4.0, 22.0)] {
            cv.circle(cx + dx * s, cy + base_h * 0.28 + dy * s, 4.0 * s, mix(sk.belly, sk.body, 0.4));
        }
    }

    // eyes
    let er = if look.adult { 17.0 } else { 20.0 } * s;
    let ey = cy - bh * 0.42;
    for sx in [-1.0f32, 1.0] {
        let ex = cx + sx * bw * 0.52;
        if pose.dazed {
            // stunned: a white eye with a cross over it
            cv.ellipse(ex, ey, er, er, rgb(250, 250, 250), 1.0);
            let k = er * 0.62;
            cv.line(ex - k, ey - k, ex + k, ey + k, 3.2 * s, INK);
            cv.line(ex - k, ey + k, ex + k, ey - k, 3.2 * s, INK);
        } else if pose.eyes_open < 0.15 {
            // closed: a gentle arc
            let n = 6;
            let mut prev = (ex - er, ey);
            for i in 1..=n {
                let t = i as f32 / n as f32;
                let x = ex - er + 2.0 * er * t;
                let y = ey + 5.0 * s * (1.0 - (2.0 * t - 1.0).powi(2));
                cv.line(prev.0, prev.1, x, y, 2.4 * s, INK);
                prev = (x, y);
            }
        } else {
            cv.ellipse(ex, ey, er, er * pose.eyes_open, rgb(250, 250, 250), 1.0);
            cv.ellipse(ex - sx * er * 0.08, ey + er * 0.1, er * 0.46, er * 0.46 * pose.eyes_open, INK, 1.0);
            cv.circle(ex - sx * er * 0.08 - er * 0.14, ey + er * 0.1 - er * 0.18 * pose.eyes_open, er * 0.14, rgb(255, 255, 255));
        }
        if pose.brow > 0.0 {
            let b = pose.brow;
            let outer = (ex + sx * er, ey - er - 2.0 * s + b * 7.0 * s);
            let inner = (ex - sx * er * 0.9, ey - er - 2.0 * s - b * 8.0 * s);
            cv.line(outer.0, outer.1, inner.0, inner.1, 2.8 * s, INK);
        }
        if pose.tear && sx < 0.0 {
            cv.ellipse(ex, ey + er + 9.0 * s, 3.5 * s, 6.5 * s, rgb(150, 205, 255), 0.95);
        }
    }

    // mouth
    let my = cy + bh * 0.08;
    let mw = bw * 0.46;
    if pose.mouth_open > 0.05 {
        let o = pose.mouth_open.clamp(0.0, 1.0);
        cv.ellipse(cx, my + 3.0 * s, mw * 0.72, (3.0 + 15.0 * o) * s, rgb(70, 25, 40), 1.0);
        if o > 0.5 {
            cv.ellipse(cx, my + (3.0 + 10.0 * o) * s, mw * 0.4, 5.0 * s, rgb(235, 110, 130), 1.0);
        }
    } else {
        let n = 8;
        let pt = |i: usize| {
            let t = i as f32 / n as f32 * 2.0 - 1.0;
            (cx + t * mw, my + pose.mouth_curve * 9.0 * s * (1.0 - t * t))
        };
        for i in 0..n {
            let (a, b) = (pt(i), pt(i + 1));
            cv.line(a.0, a.1, b.0, b.1, 2.3 * s, INK);
        }
    }

    // sleep letters
    for k in 0..pose.zzz.min(3) {
        let size = (9.0 + 4.0 * k as f32) * s;
        let x = cx + bw * 0.7 + k as f32 * 15.0 * s;
        let y = top - 6.0 * s - k as f32 * 17.0 * s;
        let c = rgb(225, 235, 255);
        cv.line(x, y, x + size, y, 2.2 * s, c);
        cv.line(x + size, y, x, y + size, 2.2 * s, c);
        cv.line(x, y + size, x + size, y + size, 2.2 * s, c);
    }
}

fn pose_seq(f: impl Fn(usize) -> Pose, n: usize) -> Vec<Pose> {
    (0..n).map(f).collect()
}

/// The animations of a look: name, frames per second, poses.
fn animation_poses() -> Vec<(&'static str, u8, Vec<Pose>)> {
    let wave = |i: usize, n: usize| (i as f32 / n as f32 * std::f32::consts::TAU).sin();
    vec![
        (
            "idle",
            6,
            pose_seq(
                |i| Pose {
                    dy: 3.0 + 3.0 * wave(i, 6),
                    squash: 1.0 + 0.02 * wave(i + 3, 6),
                    eyes_open: if i == 4 { 0.1 } else { 1.0 },
                    mouth_curve: 0.6,
                    ..Pose::default()
                },
                6,
            ),
        ),
        (
            "eat",
            8,
            pose_seq(
                |i| {
                    let open = [0.0, 0.2, 0.9, 1.0, 0.1, 0.5][i];
                    Pose {
                        mouth_open: open,
                        dy: if i % 2 == 0 { 2.0 } else { 0.0 },
                        mouth_curve: 0.8,
                        eyes_open: if i == 5 { 0.1 } else { 1.0 },
                        ..Pose::default()
                    }
                },
                6,
            ),
        ),
        (
            "play",
            10,
            pose_seq(
                |i| {
                    let heights = [0.0, 14.0, 28.0, 14.0, 0.0, 0.0];
                    let squash = [0.92, 1.04, 1.05, 1.02, 0.9, 1.0][i];
                    Pose {
                        dy: heights[i],
                        squash,
                        arms_up: if (1..=3).contains(&i) { 1.0 } else { 0.3 },
                        mouth_open: if (1..=3).contains(&i) { 0.7 } else { 0.0 },
                        mouth_curve: 1.0,
                        ..Pose::default()
                    }
                },
                6,
            ),
        ),
        (
            "sleep",
            3,
            pose_seq(
                |i| Pose {
                    dy: 1.0 + 1.5 * wave(i, 4),
                    squash: 1.0 + 0.025 * wave(i, 4),
                    eyes_open: 0.0,
                    mouth_curve: 0.3,
                    zzz: [1, 2, 3, 2][i],
                    ..Pose::default()
                },
                4,
            ),
        ),
        (
            "sad",
            4,
            pose_seq(
                |i| Pose {
                    dy: 0.0,
                    squash: 0.97 + 0.015 * wave(i, 4),
                    eyes_open: 0.8,
                    brow: 1.0,
                    mouth_curve: -1.0,
                    tear: i % 2 == 1,
                    ..Pose::default()
                },
                4,
            ),
        ),
        // unwell: swaying with crossed-out eyes and a wobbly mouth
        (
            "stun",
            5,
            pose_seq(
                |i| Pose {
                    dx: [-5.0, 0.0, 5.0, 0.0][i],
                    squash: 0.95 + 0.02 * wave(i, 4),
                    dazed: true,
                    mouth_curve: -0.4,
                    ..Pose::default()
                },
                4,
            ),
        ),
        // evolving: crouch, jump with the arms up and sway, land and stand (the game holds the
        // last picture and adds the flash and the stars itself)
        (
            "evolve",
            8,
            pose_seq(
                |i| {
                    let peak = (2..=5).contains(&i);
                    Pose {
                        dy: [0.0, 6.0, 18.0, 30.0, 30.0, 18.0, 6.0, 3.0][i],
                        squash: [0.88, 1.0, 1.06, 1.08, 1.08, 1.04, 0.96, 1.0][i],
                        dx: [0.0, -3.0, 3.0, -3.0, 3.0, -3.0, 0.0, 0.0][i],
                        arms_up: if peak { 0.7 } else { 0.2 },
                        mouth_open: if peak { 0.7 } else { 0.0 },
                        mouth_curve: 1.0,
                        eyes_open: if (3..=4).contains(&i) { 0.1 } else { 1.0 },
                        ..Pose::default()
                    }
                },
                8,
            ),
        ),
    ]
}

/// All animations of one look as canvases.
pub fn animations(look: Look) -> Vec<(&'static str, u8, Vec<Canvas>)> {
    animation_poses()
        .into_iter()
        .map(|(name, fps, poses)| (name, fps, poses.into_iter().map(|p| draw(look, p)).collect()))
        .collect()
}

// ---- egg ----

const EGG_CX: f32 = 120.0;
const EGG_CY: f32 = 140.0;
const EGG_RX: f32 = 62.0;
const EGG_RY: f32 = 78.0;

fn rotate(p: (f32, f32), pivot: (f32, f32), ang: f32) -> (f32, f32) {
    let (s, c) = ang.sin_cos();
    let (dx, dy) = (p.0 - pivot.0, p.1 - pivot.1);
    (pivot.0 + dx * c - dy * s, pivot.1 + dx * s + dy * c)
}

fn egg_color() -> Rgb {
    rgb(246, 238, 210)
}

/// An egg, tilted around its bottom by `ang` radians, with 0, 1 or 2 stages of cracks.
pub fn egg(ang: f32, cracks: u8) -> Canvas {
    let mut cv = Canvas::new(SIZE, SIZE);
    let pivot = (EGG_CX, GROUND);
    cv.ellipse(EGG_CX, GROUND, 58.0, 9.0, rgb(0, 0, 0), 0.22);
    // the egg itself, tested in its own (untilted) coordinates
    cv.shape(
        (EGG_CX - 100.0, EGG_CY - 100.0, EGG_CX + 100.0, GROUND + 5.0),
        move |x, y| {
            let (ux, uy) = rotate((x, y), pivot, -ang);
            ((ux - EGG_CX) / EGG_RX).powi(2) + ((uy - EGG_CY) / EGG_RY).powi(2) <= 1.0
        },
        egg_color(),
        1.0,
    );
    // spots and a highlight
    for (dx, dy, r) in [(-26.0, 10.0, 8.0), (20.0, -24.0, 6.5), (30.0, 28.0, 9.0), (-10.0, 46.0, 6.0), (-30.0, -30.0, 5.0)] {
        let p = rotate((EGG_CX + dx, EGG_CY + dy), pivot, ang);
        cv.circle(p.0, p.1, r, rgb(205, 175, 125));
    }
    let h = rotate((EGG_CX - 30.0, EGG_CY - 46.0), pivot, ang);
    cv.ellipse(h.0, h.1, 9.0, 16.0, rgb(255, 255, 255), 0.6);
    // cracks
    let zig = |pts: &[(f32, f32)], cv: &mut Canvas| {
        let q: Vec<_> = pts.iter().map(|p| rotate(*p, pivot, ang)).collect();
        for w in q.windows(2) {
            cv.line(w[0].0, w[0].1, w[1].0, w[1].1, 2.2, rgb(95, 70, 50));
        }
    };
    if cracks >= 1 {
        zig(&[(112.0, 70.0), (126.0, 90.0), (110.0, 106.0), (128.0, 124.0)], &mut cv);
    }
    if cracks >= 2 {
        zig(&[(152.0, 96.0), (138.0, 114.0), (154.0, 132.0)], &mut cv);
        zig(&[(88.0, 120.0), (104.0, 138.0), (92.0, 154.0)], &mut cv);
    }
    cv
}

/// The animation of an egg that wobbles.
pub fn egg_wobble() -> Vec<Canvas> {
    [0.0f32, 0.07, 0.0, -0.07].iter().map(|a| egg(*a, 0)).collect()
}

/// The lower half of a broken egg shell, with a jagged edge.
fn shell_bottom(cv: &mut Canvas) {
    cv.shape(
        (EGG_CX - 70.0, 140.0, EGG_CX + 70.0, GROUND),
        |x, y| {
            let zig = if ((x / 13.0) as i32) % 2 == 0 { 0.0 } else { -11.0 };
            ((x - EGG_CX) / EGG_RX).powi(2) + ((y - EGG_CY) / EGG_RY).powi(2) <= 1.0 && y > 158.0 + zig
        },
        egg_color(),
        1.0,
    );
    for (dx, dy) in [(-30.0, 185.0), (24.0, 195.0), (0.0, 175.0)] {
        cv.circle(EGG_CX + dx, dy, 6.0, rgb(205, 175, 125));
    }
}

/// Two shell pieces flying off, `t` from 0 (just broken) to 1 (gone).
fn shards(cv: &mut Canvas, t: f32, alpha: f32) {
    let lift = 30.0 + 60.0 * t;
    let c = egg_color();
    cv.polygon_alpha(&[(70.0 - 20.0 * t, 120.0 - lift), (110.0 - 20.0 * t, 90.0 - lift), (100.0 - 20.0 * t, 140.0 - lift)], c, alpha);
    cv.polygon_alpha(&[(150.0 + 20.0 * t, 130.0 - lift), (175.0 + 20.0 * t, 100.0 - lift), (185.0 + 20.0 * t, 145.0 - lift)], c, alpha);
}

/// A baby breaks out of its egg: eight frames (the egg shakes and cracks, the shell breaks, the
/// baby shows up).
pub fn hatch(skin: u8) -> Vec<Canvas> {
    let look = Look { adult: false, skin };
    let mut frames = vec![egg(0.04, 0), egg(-0.05, 1), egg(0.06, 2), egg(-0.07, 2)];
    // 4: the baby peeks out of the lower shell
    let mut f = Canvas::new(SIZE, SIZE);
    draw_into(&mut f, look, Pose { size: 0.62, dy: 26.0, eyes_open: 0.5, mouth_curve: 0.3, ..Pose::default() });
    shell_bottom(&mut f);
    shards(&mut f, 0.0, 1.0);
    frames.push(f);
    // 5: bigger, the shell pieces fly
    let mut f = Canvas::new(SIZE, SIZE);
    draw_into(&mut f, look, Pose { size: 0.88, dy: 20.0, squash: 0.95, mouth_curve: 0.8, ..Pose::default() });
    shell_bottom(&mut f);
    shards(&mut f, 0.5, 0.8);
    frames.push(f);
    // 6: a happy jump, pieces almost gone
    let mut f = Canvas::new(SIZE, SIZE);
    draw_into(&mut f, look, Pose { size: 1.0, dy: 24.0, arms_up: 1.0, mouth_open: 0.6, ..Pose::default() });
    shards(&mut f, 1.0, 0.4);
    frames.push(f);
    // 7: standing there
    frames.push(draw(look, Pose { dy: 3.0, mouth_curve: 0.8, ..Pose::default() }));
    frames
}

// ---- poop ----

pub const POOP_SIZE: usize = 64;

pub fn poop() -> Canvas {
    let mut cv = Canvas::new(POOP_SIZE, POOP_SIZE);
    let brown = rgb(125, 80, 45);
    let light = rgb(160, 110, 65);
    cv.ellipse(32.0, 50.0, 25.0, 11.0, brown, 1.0);
    cv.ellipse(32.0, 37.0, 19.0, 10.0, brown, 1.0);
    cv.ellipse(32.0, 25.0, 12.0, 8.0, brown, 1.0);
    cv.polygon(&[(26.0, 21.0), (33.0, 6.0), (38.0, 21.0)], brown);
    cv.ellipse(24.0, 47.0, 8.0, 3.0, light, 0.8);
    cv.ellipse(26.0, 34.0, 6.0, 2.5, light, 0.8);
    for x in [27.0, 37.0] {
        cv.circle(x, 40.0, 3.2, rgb(250, 250, 250));
        cv.circle(x + 0.5, 40.5, 1.5, INK);
    }
    cv
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opaque_pixels(c: &Canvas) -> usize {
        c.to_frame().1.iter().filter(|&&a| a > 0).count()
    }

    #[test]
    fn every_look_has_the_same_animations_with_plausible_frame_counts() {
        for adult in [false, true] {
            for skin in 0..SKIN_COUNT {
                let anims = animations(Look { adult, skin });
                let names: Vec<_> = anims.iter().map(|a| (a.0, a.2.len())).collect();
                assert_eq!(names, [("idle", 6), ("eat", 6), ("play", 6), ("sleep", 4), ("sad", 4), ("stun", 4), ("evolve", 8)]);
            }
        }
    }

    #[test]
    fn the_creature_is_drawn_inside_the_frame_with_a_transparent_background() {
        for adult in [false, true] {
            for (_, _, frames) in animations(Look { adult, skin: 0 }) {
                for f in frames {
                    let n = opaque_pixels(&f);
                    assert!(n > 3_000 && n < 30_000, "{n} pixels");
                    // The corners stay empty: nothing is cut off at the frame edge.
                    let (_, a) = f.to_frame();
                    assert_eq!(a[0], 0);
                    assert!(a[..SIZE].iter().all(|&v| v == 0), "top row must be empty (adult={adult})");
                    assert!(a[(SIZE - 1) * SIZE..].iter().all(|&v| v == 0), "bottom row must be empty");
                }
            }
        }
    }

    #[test]
    fn the_skins_and_the_stages_differ() {
        let f = |adult, skin| draw(Look { adult, skin }, Pose::default()).to_frame().0;
        for a in 0..SKIN_COUNT {
            for b in a + 1..SKIN_COUNT {
                assert_ne!(f(false, a), f(false, b), "baby skins {a} and {b}");
                assert_ne!(f(true, a), f(true, b), "grown-up skins {a} and {b}");
            }
        }
        assert_ne!(f(false, 0), f(true, 0));
    }

    #[test]
    fn the_animation_frames_are_not_all_the_same() {
        for (name, _, frames) in animations(Look { adult: false, skin: 0 }) {
            let first = frames[0].to_frame().0;
            assert!(frames.iter().any(|f| f.to_frame().0 != first), "{name} does not move");
        }
    }

    #[test]
    fn the_hatch_has_eight_frames_and_ends_on_the_baby() {
        let frames = hatch(0);
        assert_eq!(frames.len(), 8);
        for f in &frames {
            assert!(opaque_pixels(f) > 2_000);
        }
        let last = frames[7].to_frame().0;
        assert_ne!(frames[0].to_frame().0, last);
    }

    #[test]
    fn egg_poop_and_cracks_are_drawn() {
        assert_ne!(egg(0.0, 0).to_frame().0, egg(0.0, 2).to_frame().0);
        assert_eq!(egg_wobble().len(), 4);
        let p = poop();
        assert_eq!((p.w, p.h), (64, 64));
        assert!(opaque_pixels(&p) > 800);
    }
}
