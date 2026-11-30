//! The placeholder icons, 48 x 48: needs, actions, food kinds and a few signs. The names are
//! at most 8 characters, so that they also work as FAT 8.3 file names on the SD card.
use crate::canvas::{rgb, Canvas, Rgb};

pub const SIZE: usize = 48;

const INK: Rgb = [40.0, 35.0, 55.0];

fn fish(cv: &mut Canvas, cx: f32, cy: f32, k: f32, body: Rgb) {
    cv.polygon(&[(cx + 8.0 * k, cy), (cx + 20.0 * k, cy - 9.0 * k), (cx + 20.0 * k, cy + 9.0 * k)], body);
    cv.ellipse(cx, cy, 14.0 * k, 9.0 * k, body, 1.0);
    cv.circle(cx - 7.0 * k, cy - 2.0 * k, 1.8 * k, INK);
}

fn heart(cv: &mut Canvas, cx: f32, cy: f32, k: f32, c: Rgb) {
    cv.circle(cx - 7.0 * k, cy - 5.0 * k, 8.5 * k, c);
    cv.circle(cx + 7.0 * k, cy - 5.0 * k, 8.5 * k, c);
    cv.polygon(&[(cx - 15.0 * k, cy - 2.0 * k), (cx + 15.0 * k, cy - 2.0 * k), (cx, cy + 15.0 * k)], c);
}

/// All icons: name and picture.
pub fn all() -> Vec<(&'static str, Canvas)> {
    let mut v: Vec<(&'static str, Canvas)> = Vec::new();
    let mut add = |name: &'static str, draw: &dyn Fn(&mut Canvas)| {
        let mut cv = Canvas::new(SIZE, SIZE);
        draw(&mut cv);
        v.push((name, cv));
    };

    // needs
    add("nfood", &|cv| fish(cv, 22.0, 24.0, 1.0, rgb(245, 160, 70)));
    add("njoy", &|cv| {
        cv.circle(24.0, 24.0, 19.0, rgb(250, 205, 70));
        cv.circle(17.0, 19.0, 2.8, INK);
        cv.circle(31.0, 19.0, 2.8, INK);
        for i in 0..6 {
            let (t0, t1) = (i as f32 / 6.0 * 2.0 - 1.0, (i + 1) as f32 / 6.0 * 2.0 - 1.0);
            cv.line(24.0 + t0 * 10.0, 29.0 + 5.0 * (1.0 - t0 * t0), 24.0 + t1 * 10.0, 29.0 + 5.0 * (1.0 - t1 * t1), 1.8, INK);
        }
    });
    add("nenergy", &|cv| {
        cv.polygon(&[(28.0, 3.0), (11.0, 27.0), (22.0, 27.0), (18.0, 45.0), (37.0, 19.0), (26.0, 19.0)], rgb(250, 215, 60));
    });
    add("nhygiene", &|cv| {
        cv.polygon(&[(24.0, 3.0), (38.0, 27.0), (10.0, 27.0)], rgb(90, 175, 240));
        cv.circle(24.0, 29.0, 14.0, rgb(90, 175, 240));
        cv.ellipse(18.0, 27.0, 3.0, 5.5, rgb(210, 235, 255), 0.85);
    });

    // actions
    add("afeed", &|cv| {
        cv.circle(24.0, 28.0, 15.0, rgb(225, 70, 60));
        cv.ellipse(24.0, 14.0, 3.0, 5.0, rgb(110, 75, 40), 1.0);
        cv.ellipse(31.0, 11.0, 8.0, 4.0, rgb(90, 175, 80), 1.0);
        cv.ellipse(18.0, 24.0, 3.5, 5.5, rgb(255, 255, 255), 0.4);
    });
    add("aplay", &|cv| {
        // a game controller: a dark edge, a light body with two grips, a cross on the left and
        // two buttons on the right
        let body = rgb(205, 212, 232);
        for (edge, grow) in [(true, 1.6), (false, 0.0)] {
            let c = if edge { INK } else { body };
            cv.ellipse(24.0, 25.0, 19.0 + grow, 11.0 + grow, c, 1.0);
            cv.circle(10.5, 32.0, 7.5 + grow, c);
            cv.circle(37.5, 32.0, 7.5 + grow, c);
        }
        // the cross
        cv.rect(8.0, 22.0, 20.0, 26.0, INK);
        cv.rect(12.0, 18.0, 16.0, 30.0, INK);
        // the buttons
        cv.circle(34.0, 22.0, 3.2, rgb(225, 70, 60));
        cv.circle(39.5, 27.5, 3.2, rgb(90, 175, 240));
        // the two small keys in the middle
        cv.rect(21.0, 24.0, 23.0, 28.0, INK);
        cv.rect(25.0, 24.0, 27.0, 28.0, INK);
    });
    add("abath", &|cv| {
        for (x, y, r) in [(16.0, 30.0, 10.0), (31.0, 25.0, 12.0), (24.0, 12.0, 7.0), (36.0, 40.0, 5.0)] {
            cv.circle(x, y, r, rgb(150, 210, 250));
            cv.ellipse(x - r * 0.35, y - r * 0.4, r * 0.25, r * 0.4, rgb(255, 255, 255), 0.8);
        }
    });
    add("afight", &|cv| {
        // two crossed swords with a dark outline, so they read on the light button as well as on a dark one
        let (blade, hilt, edge) = (rgb(215, 220, 232), rgb(150, 100, 60), rgb(52, 40, 36));
        for (x0, x1) in [(10.0, 38.0), (38.0, 10.0)] {
            cv.line(x0, 40.0, x1, 8.0, 5.6, edge);
        }
        for (x0, x1) in [(10.0, 38.0), (38.0, 10.0)] {
            cv.line(x0, 40.0, x1, 8.0, 3.4, blade);
            let (hx, hy) = (x0 + (x1 - x0) * 0.78, 40.0 - 32.0 * 0.78);
            cv.line(hx - 6.0, hy + 5.0, hx + 6.0, hy - 5.0, 2.6, hilt);
        }
        cv.circle(24.0, 24.0, 3.0, rgb(250, 215, 90));
    });
    add("alight", &|cv| {
        // a crescent: a disc without the part covered by a second disc
        cv.shape(
            (0.0, 0.0, 48.0, 48.0),
            |x, y| (x - 22.0).powi(2) + (y - 24.0).powi(2) <= 289.0 && (x - 30.0).powi(2) + (y - 19.0).powi(2) > 225.0,
            rgb(250, 235, 150),
            1.0,
        );
    });

    // signs
    add("heart", &|cv| heart(cv, 24.0, 22.0, 1.15, rgb(235, 70, 100)));
    add("settings", &|cv| {
        let c = rgb(170, 175, 190);
        for k in 0..8 {
            let a = k as f32 / 8.0 * std::f32::consts::TAU;
            cv.line(24.0 + 14.0 * a.cos(), 24.0 + 14.0 * a.sin(), 24.0 + 19.0 * a.cos(), 24.0 + 19.0 * a.sin(), 3.2, c);
        }
        cv.circle(24.0, 24.0, 15.0, c);
        cv.circle(24.0, 24.0, 6.0, INK);
    });
    add("evolve", &|cv| {
        let c = rgb(110, 210, 120);
        cv.polygon(&[(24.0, 3.0), (43.0, 24.0), (30.0, 24.0), (30.0, 44.0), (18.0, 44.0), (18.0, 24.0), (5.0, 24.0)], c);
    });

    // food kinds
    add("food0", &|cv| fish(cv, 22.0, 24.0, 1.0, rgb(110, 175, 235)));
    add("food1", &|cv| {
        let c = rgb(235, 175, 190);
        cv.shape((4.0, 4.0, 44.0, 44.0), |x, y| ((x - 24.0) / 20.0).powi(2) + ((y - 30.0) / 22.0).powi(2) <= 1.0 && y < 40.0, c, 1.0);
        for k in 0..5 {
            let a = (k as f32 - 2.0) * 0.5;
            cv.line(24.0, 38.0, 24.0 + 18.0 * a.sin(), 38.0 - 24.0 * a.cos(), 1.4, rgb(190, 120, 140));
        }
        cv.rect(16.0, 38.0, 32.0, 43.0, rgb(190, 120, 140));
    });
    add("food2", &|cv| {
        let c = rgb(60, 165, 90);
        let n = 10;
        let pt = |i: usize| (24.0 + 8.0 * (i as f32 * 0.9).sin(), 44.0 - i as f32 * 4.2);
        for i in 0..n {
            let (a, b) = (pt(i), pt(i + 1));
            cv.line(a.0, a.1, b.0, b.1, 3.6, c);
        }
        cv.ellipse(34.0, 20.0, 6.0, 3.0, c, 1.0);
        cv.ellipse(14.0, 30.0, 6.0, 3.0, c, 1.0);
    });
    add("candy", &|cv| {
        cv.rect(8.0, 24.0, 40.0, 42.0, rgb(240, 190, 130));
        cv.rect(8.0, 24.0, 40.0, 30.0, rgb(250, 235, 220));
        cv.circle(24.0, 20.0, 6.0, rgb(225, 50, 70));
        cv.line(24.0, 14.0, 28.0, 6.0, 1.6, rgb(90, 130, 60));
        for x in [14.0, 24.0, 34.0] {
            cv.line(x, 33.0, x, 38.0, 1.5, rgb(200, 90, 100));
        }
    });
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_sixteen_distinct_named_icons_of_the_same_size() {
        let icons = all();
        assert_eq!(icons.len(), 16);
        let mut names: Vec<_> = icons.iter().map(|i| i.0).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 16);
        for (name, cv) in &icons {
            assert_eq!((cv.w, cv.h), (SIZE, SIZE), "{name}");
            let n = cv.to_frame().1.iter().filter(|&&a| a > 0).count();
            assert!(n > 150, "{name} is nearly empty ({n} pixels)");
        }
    }

    #[test]
    fn the_icons_look_different_from_each_other() {
        let frames: Vec<_> = all().into_iter().map(|(n, c)| (n, c.to_frame().0)).collect();
        for i in 0..frames.len() {
            for j in i + 1..frames.len() {
                assert_ne!(frames[i].1, frames[j].1, "{} and {}", frames[i].0, frames[j].0);
            }
        }
    }
}
