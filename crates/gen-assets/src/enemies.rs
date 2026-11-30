//! The placeholder enemies of the battle: five simple creatures (boar, wolf, kobold, crab, spider,
//! in the order of `murlocgotchi_core::EnemyKind::ALL`), each with the animations `idle`, `attack`,
//! `hurt` and `defeat`, 160 x 160 pixels. The enemy looks to the left, towards the player.
//! Own drawings made for this project, no game art.
use crate::canvas::{rgb, Canvas, Rgb};

/// The size of an enemy picture (smaller than the creature's 240: two creatures share the screen).
pub const SIZE: usize = 160;
pub const KINDS: usize = 5;
/// The kinds as they appear in the file names `spr/e<index><slot>.mgi`.
pub const NAMES: [&str; KINDS] = ["boar", "wolf", "kobold", "crab", "spider"];

const INK: Rgb = [30.0, 26.0, 40.0];
const WHITE: Rgb = [255.0, 255.0, 255.0];

/// How an enemy stands in one picture.
#[derive(Clone, Copy)]
struct Pose {
    /// Shift to the right and down, in pixels.
    dx: f32,
    dy: f32,
    /// Vertical squash: 1 upright, small = flattened (the defeat).
    squash: f32,
    /// 0..1 of white blended into the colors (a hit).
    flash: f32,
    alpha: f32,
}

const REST: Pose = Pose { dx: 0.0, dy: 0.0, squash: 1.0, flash: 0.0, alpha: 1.0 };

/// The animations: name, pictures per second, poses.
fn poses() -> Vec<(&'static str, u8, Vec<Pose>)> {
    let bob = |i: f32| Pose { dy: -3.0 * (i * std::f32::consts::FRAC_PI_2).sin(), ..REST };
    vec![
        ("idle", 5, (0..4).map(|i| bob(i as f32)).collect()),
        ("attack", 8, [0.0, -14.0, -30.0, -10.0].iter().map(|&dx| Pose { dx, ..REST }).collect()),
        ("hurt", 8, vec![Pose { dx: 6.0, flash: 0.8, ..REST }, Pose { dx: -5.0, flash: 0.5, ..REST }, Pose { dx: 3.0, flash: 0.2, ..REST }]),
        ("defeat", 5, [(1.0, 1.0), (0.8, 0.9), (0.5, 0.75), (0.25, 0.6)].iter().map(|&(squash, alpha)| Pose { dy: (1.0 - squash) * 60.0, squash, alpha, ..REST }).collect()),
    ]
}

fn tint(c: Rgb, flash: f32) -> Rgb {
    [c[0] + (255.0 - c[0]) * flash, c[1] + (255.0 - c[1]) * flash, c[2] + (255.0 - c[2]) * flash]
}

/// Draw one enemy of `kind` in `pose`.
fn draw(kind: usize, p: Pose) -> Canvas {
    let mut cv = Canvas::new(SIZE, SIZE);
    // the ground line is y = 140; `y(v)` squashes what is above it
    let ground = 140.0 + p.dy;
    let x = |v: f32| v + p.dx;
    let y = |v: f32| ground - (140.0 - v) * p.squash;
    let ry = |v: f32| v * p.squash;
    let c = |col: Rgb| tint(col, p.flash);
    let eye = |cv: &mut Canvas, ex: f32, ey: f32, r: f32| {
        cv.circle(x(ex), y(ey), r, c(WHITE));
        cv.circle(x(ex - r * 0.3), y(ey), r * 0.5, INK);
    };
    match kind {
        // boar: a round brown body, a snout with two tusks
        0 => {
            let brown = rgb(130, 85, 55);
            for lx in [60.0, 82.0, 108.0, 126.0] {
                cv.rect(x(lx - 5.0), y(120.0), x(lx + 5.0), y(140.0), c(rgb(95, 60, 40)));
            }
            cv.ellipse(x(88.0), y(98.0), 50.0, ry(34.0), c(brown), p.alpha);
            cv.ellipse(x(44.0), y(104.0), 22.0, ry(18.0), c(rgb(150, 100, 70)), p.alpha);
            cv.ellipse(x(26.0), y(108.0), 8.0, ry(7.0), c(rgb(210, 150, 140)), p.alpha);
            cv.polygon(&[(x(34.0), y(114.0)), (x(28.0), y(130.0)), (x(42.0), y(118.0))], c(rgb(245, 240, 220)));
            eye(&mut cv, 44.0, 94.0, 4.0);
            cv.polygon(&[(x(50.0), y(80.0)), (x(60.0), y(60.0)), (x(66.0), y(82.0))], c(brown));
        }
        // wolf: a lean grey body, pointed ears, a long tail
        1 => {
            let grey = rgb(130, 135, 150);
            for lx in [56.0, 74.0, 112.0, 130.0] {
                cv.rect(x(lx - 4.0), y(112.0), x(lx + 4.0), y(140.0), c(rgb(100, 104, 118)));
            }
            cv.ellipse(x(96.0), y(96.0), 48.0, ry(24.0), c(grey), p.alpha);
            cv.polygon(&[(x(138.0), y(88.0)), (x(158.0), y(60.0)), (x(150.0), y(100.0))], c(grey));
            cv.ellipse(x(52.0), y(80.0), 22.0, ry(18.0), c(rgb(150, 154, 168)), p.alpha);
            cv.polygon(&[(x(30.0), y(86.0)), (x(8.0), y(94.0)), (x(34.0), y(100.0))], c(rgb(150, 154, 168)));
            cv.polygon(&[(x(46.0), y(66.0)), (x(52.0), y(40.0)), (x(60.0), y(66.0))], c(grey));
            cv.polygon(&[(x(60.0), y(68.0)), (x(70.0), y(44.0)), (x(74.0), y(72.0))], c(grey));
            eye(&mut cv, 44.0, 78.0, 3.5);
        }
        // kobold: a small round creature with big ears and a candle on its head
        2 => {
            let sand = rgb(190, 150, 90);
            cv.ellipse(x(80.0), y(110.0), 30.0, ry(30.0), c(rgb(150, 110, 70)), p.alpha);
            cv.circle(x(80.0), y(66.0), 26.0 * p.squash.max(0.5), c(sand));
            cv.polygon(&[(x(56.0), y(66.0)), (x(30.0), y(44.0)), (x(58.0), y(54.0))], c(sand));
            cv.polygon(&[(x(104.0), y(66.0)), (x(130.0), y(44.0)), (x(102.0), y(54.0))], c(sand));
            cv.rect(x(76.0), y(30.0), x(84.0), y(42.0), c(rgb(240, 235, 210)));
            cv.ellipse(x(80.0), y(26.0), 4.0, ry(7.0), c(rgb(255, 190, 60)), p.alpha);
            eye(&mut cv, 70.0, 66.0, 5.0);
            eye(&mut cv, 90.0, 66.0, 5.0);
            cv.rect(x(60.0), y(138.0), x(76.0), y(142.0), c(rgb(110, 80, 50)));
            cv.rect(x(86.0), y(138.0), x(102.0), y(142.0), c(rgb(110, 80, 50)));
        }
        // crab: a wide red shell, two raised claws, stalked eyes
        3 => {
            let red = rgb(210, 70, 60);
            for k in 0..3 {
                let lx = 50.0 + k as f32 * 22.0;
                cv.line(x(lx), y(112.0), x(lx - 14.0), y(138.0), 3.0, c(rgb(170, 50, 45)));
                cv.line(x(160.0 - lx), y(112.0), x(160.0 - lx + 14.0), y(138.0), 3.0, c(rgb(170, 50, 45)));
            }
            cv.ellipse(x(80.0), y(104.0), 46.0, ry(26.0), c(red), p.alpha);
            cv.line(x(40.0), y(92.0), x(22.0), y(60.0), 5.0, c(red));
            cv.circle(x(18.0), y(52.0), 14.0, c(red));
            cv.polygon(&[(x(10.0), y(44.0)), (x(18.0), y(52.0)), (x(8.0), y(58.0))], c(INK));
            cv.line(x(120.0), y(92.0), x(138.0), y(60.0), 5.0, c(red));
            cv.circle(x(142.0), y(52.0), 14.0, c(red));
            cv.line(x(68.0), y(84.0), x(66.0), y(66.0), 3.0, c(red));
            cv.line(x(92.0), y(84.0), x(94.0), y(66.0), 3.0, c(red));
            eye(&mut cv, 66.0, 62.0, 5.0);
            eye(&mut cv, 94.0, 62.0, 5.0);
        }
        // spider: a dark round body, eight legs, red eyes
        _ => {
            let dark = rgb(60, 50, 70);
            for k in 0..4 {
                let sy = 96.0 + k as f32 * 10.0;
                let reach = 54.0 - k as f32 * 6.0;
                cv.line(x(80.0), y(sy), x(80.0 - reach), y(sy - 22.0 + k as f32 * 14.0), 3.0, c(dark));
                cv.line(x(80.0), y(sy), x(80.0 + reach), y(sy - 22.0 + k as f32 * 14.0), 3.0, c(dark));
            }
            cv.ellipse(x(80.0), y(100.0), 32.0, ry(28.0), c(dark), p.alpha);
            cv.circle(x(54.0), y(92.0), 17.0 * p.squash.max(0.5), c(rgb(80, 68, 92)));
            for (ex, ey) in [(48.0, 86.0), (58.0, 84.0), (46.0, 96.0), (56.0, 96.0)] {
                cv.circle(x(ex), y(ey), 3.0, c(rgb(240, 60, 60)));
            }
        }
    }
    cv
}

/// All animations of one kind as canvases: name, pictures per second, pictures.
pub fn animations(kind: usize) -> Vec<(&'static str, u8, Vec<Canvas>)> {
    poses().into_iter().map(|(name, fps, ps)| (name, fps, ps.into_iter().map(|p| draw(kind, p)).collect())).collect()
}
