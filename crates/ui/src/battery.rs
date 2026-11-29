//! The battery indicator at the very top of the screen: a small battery that fills with the charge
//! and changes its color as it runs low.
//!
//! - above 20 %: green charge in a white frame
//! - 11 to 20 %: yellow with a touch of orange, the frame too
//! - 6 to 10 %: red, the frame too
//! - 5 % and below: red, blinking
use crate::fb::{rgb565, Framebuffer};
use crate::layout::{Rect, BATTERY};

/// What the power chip reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Battery {
    /// 0 to 100.
    pub percent: u8,
    pub charging: bool,
}

/// Highest charge that still counts as "yellow", "red" and "blinking".
const YELLOW_UP_TO: u8 = 20;
const RED_UP_TO: u8 = 10;
const BLINK_UP_TO: u8 = 5;
/// The indicator is shown for this long and hidden for as long while it blinks.
const BLINK_HALF_MS: u64 = 500;

const GREEN: u16 = rgb565(90, 200, 100);
const YELLOW: u16 = rgb565(245, 190, 45);
const RED: u16 = rgb565(230, 70, 60);
const OUTLINE: u16 = rgb565(235, 238, 245);
const EMPTY: u16 = rgb565(30, 34, 50);

impl Battery {
    /// The color of the charge for this percentage.
    pub fn color(&self) -> u16 {
        match self.percent {
            0..=RED_UP_TO => RED,
            11..=YELLOW_UP_TO => YELLOW,
            _ => GREEN,
        }
    }

    /// Whether the indicator blinks (a battery that is nearly empty).
    pub fn blinks(&self) -> bool {
        self.percent <= BLINK_UP_TO
    }

    /// Whether the indicator is drawn at `now_ms` (always, unless it blinks).
    pub fn visible(&self, now_ms: u64) -> bool {
        !self.blinks() || (now_ms / BLINK_HALF_MS) % 2 == 0
    }

    /// The width in pixels of the charge inside the battery (`inner_w` wide when full).
    fn fill_width(&self, inner_w: i32) -> i32 {
        let w = inner_w * i32::from(self.percent.min(100)) / 100;
        // a little charge must still show
        if self.percent > 0 { w.max(2) } else { 0 }
    }

    /// Draw the indicator into `BATTERY`.
    pub fn draw(&self, fb: &mut Framebuffer, now_ms: u64) {
        if !self.visible(now_ms) {
            return;
        }
        let r: Rect = BATTERY;
        let body_w = r.w - NUB;
        // the body and its contact on the right; when the charge runs low the frame warns too,
        // because the colored part of the inside is only a sliver then
        let frame = if self.percent <= YELLOW_UP_TO { self.color() } else { OUTLINE };
        fb.fill_rect(r.x, r.y, body_w, r.h, frame);
        fb.fill_rect(r.x + body_w, r.y + r.h / 4, NUB, r.h / 2, frame);
        // the inside: empty track, then the charge from the left
        let (ix, iy, iw, ih) = (r.x + BORDER, r.y + BORDER, body_w - 2 * BORDER, r.h - 2 * BORDER);
        fb.fill_rect(ix, iy, iw, ih, EMPTY);
        fb.fill_rect(ix, iy, self.fill_width(iw), ih, self.color());
    }
}

/// The contact on the right end of the battery, and the border around the charge.
const NUB: i32 = 4;
const BORDER: i32 = 3;

#[cfg(test)]
mod tests {
    use super::*;

    fn at(percent: u8) -> Battery {
        Battery { percent, charging: false }
    }

    #[test]
    fn the_color_follows_the_thresholds() {
        for p in [100, 60, 21] {
            assert_eq!(at(p).color(), GREEN, "{p} %");
        }
        for p in [20, 15, 11] {
            assert_eq!(at(p).color(), YELLOW, "{p} %");
        }
        for p in [10, 8, 6, 5, 0] {
            assert_eq!(at(p).color(), RED, "{p} %");
        }
    }

    #[test]
    fn only_a_nearly_empty_battery_blinks() {
        for p in [100, 20, 10, 6] {
            assert!(!at(p).blinks() && at(p).visible(0) && at(p).visible(BLINK_HALF_MS), "{p} %");
        }
        for p in [5, 3, 0] {
            let b = at(p);
            assert!(b.blinks(), "{p} %");
            assert!(b.visible(0) && !b.visible(BLINK_HALF_MS) && b.visible(2 * BLINK_HALF_MS), "{p} %");
        }
    }

    #[test]
    fn the_charge_is_proportional_and_a_little_charge_still_shows() {
        assert_eq!(at(100).fill_width(40), 40);
        assert_eq!(at(50).fill_width(40), 20);
        assert_eq!(at(3).fill_width(40), 2);
        assert_eq!(at(0).fill_width(40), 0);
    }

    #[test]
    fn drawing_fills_the_battery_with_its_color_and_a_hidden_blink_draws_nothing() {
        let mut fb = Framebuffer::new(false);
        let inside = |fb: &Framebuffer, dx: i32| fb.get(BATTERY.x + BORDER + dx, BATTERY.y + BATTERY.h / 2);
        at(80).draw(&mut fb, 0);
        assert_eq!(inside(&fb, 2), GREEN);
        // beyond 80 % of the inside it is the empty track
        assert_eq!(inside(&fb, BATTERY.w - NUB - 2 * BORDER - 2), EMPTY);

        // the frame is white while the charge is fine and takes the warning color when it runs low
        let frame = |p: u8| {
            let mut fb = Framebuffer::new(false);
            at(p).draw(&mut fb, 0);
            fb.get(BATTERY.x, BATTERY.y + BATTERY.h / 2)
        };
        assert_eq!((frame(80), frame(21), frame(20), frame(10)), (OUTLINE, OUTLINE, YELLOW, RED));

        let mut fb = Framebuffer::new(false);
        let blinking = at(2);
        blinking.draw(&mut fb, BLINK_HALF_MS);
        assert!(fb.pixels().iter().all(|&p| p == 0), "nothing is drawn while a blinking battery is hidden");
        blinking.draw(&mut fb, 0);
        assert_eq!(inside(&fb, 0), RED);
    }
}
