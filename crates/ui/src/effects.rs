//! Small effects drawn over the creature (not part of its pictures, so they work for every
//! creature): the Zzz of a sleeper. More follow (crumbs, stars, a shield).
use crate::fb::{rgb565, Framebuffer};
use crate::layout::{Rect, CREATURE};
use crate::text::draw_label;

/// Where the Zzz rise: above the head of the lying creature (the picture sits at [`CREATURE`]).
pub const SLEEP_Z_AREA: Rect = Rect::new(CREATURE.x + 165, CREATURE.y - 25, 100, 175);

/// How long one Z takes to rise, in milliseconds, and how far apart the three are.
const Z_PERIOD_MS: u64 = 2400;
const Z_GAP_MS: u64 = 800;

/// Three Z that rise, drift to the right and grow while they go: `now_ms` is the animation clock.
pub fn sleep_z(fb: &mut Framebuffer, now_ms: u64) {
    let color = rgb565(200, 218, 255);
    for k in 0..3u64 {
        let t = ((now_ms + k * Z_GAP_MS) % Z_PERIOD_MS) as f32 / Z_PERIOD_MS as f32;
        let x = CREATURE.x + 185 + (t * 34.0) as i32 + 8 * k as i32;
        let y = CREATURE.y + 110 - (t * 120.0) as i32;
        let scale = 2 + (t * 2.2) as i32;
        draw_label(fb, x, y, "Z", scale, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fb::{H, W};

    fn lit(now_ms: u64) -> usize {
        let mut fb = Framebuffer::new(false);
        sleep_z(&mut fb, now_ms);
        fb.pixels().iter().filter(|&&p| p != 0).count()
    }

    #[test]
    fn the_z_are_drawn_move_with_time_and_stay_in_their_area() {
        assert!(lit(0) > 100 && lit(1200) > 100);
        let (mut a, mut b) = (Framebuffer::new(false), Framebuffer::new(false));
        sleep_z(&mut a, 0);
        sleep_z(&mut b, 1200);
        assert!(a.pixels() != b.pixels(), "they move");
        // every lit pixel of every moment lies inside the area the host redraws
        for now in (0..Z_PERIOD_MS).step_by(100) {
            let mut fb = Framebuffer::new(false);
            sleep_z(&mut fb, now);
            for y in 0..H as i32 {
                for x in 0..W as i32 {
                    if fb.get(x, y) != 0 {
                        assert!(SLEEP_Z_AREA.contains(x, y), "({x}, {y}) at {now} ms");
                    }
                }
            }
        }
    }
}
