//! The training game "punching bag" (strength): a bag swings on its rope, tap it as often as you
//! can for [`GAME_MS`]. A tap that lands on the bag is a hit; one beside it is nothing.
//!
//! Pure game logic like [`crate::fishing`]: the position of the bag only depends on the time
//! played, so there is no random number in it. The values marked "new" in
//! `docs/planung/10-spielwerte-phase-2.md` (section "Trainingsspiele: Umsetzung") are ours.
use crate::fishing::{Phase, HUD, TIME_BAR};
use crate::layout::{Rect, CENTER_X};
use crate::training::{sine, Clock, Redraw, Tick};

/// The length of a game (the approved value).
pub const GAME_MS: u32 = 10_000;
/// One swing there and back, in ms (new).
pub const SWING_MS: u32 = 1800;
/// How far the bag swings to each side, in pixels (new).
pub const AMPLITUDE: i32 = 88;
/// Where the rope hangs from, and how long it is.
pub const ANCHOR_Y: i32 = 150;
pub const ROPE: i32 = 170;
/// The bag is drawn as a disc of this radius.
pub const BAG_RADIUS: i32 = 48;
/// A tap closer than this to the middle of the bag is a hit (a finger is bigger than the bag's
/// middle, but not so big that the middle of the swing catches everything).
pub const HIT_RADIUS: i32 = 70;
/// How long the bag flashes after a hit.
pub const FLASH_MS: u32 = 120;

/// The middle of the bag after `played_ms` of play: a pendulum, a little higher at the ends.
pub fn bag_position(played_ms: u32) -> (i32, i32) {
    let dx = (AMPLITUDE as f32 * sine(played_ms % SWING_MS * 1000 / SWING_MS)) as i32;
    (CENTER_X + dx, ANCHOR_Y + ROPE - dx * dx / (2 * ROPE))
}

#[derive(Debug, Clone)]
pub struct BagGame {
    clock: Clock,
    hits: u32,
    /// The rest of the flash of the last hit.
    flash_ms: u32,
    phase: Phase,
    redraw: Redraw,
    /// The width of the filled part of the time bar when it was last drawn, in pixels.
    bar_px: i32,
}

impl BagGame {
    /// A new game starting at the host's time `now_ms`.
    pub fn new(now_ms: u64) -> Self {
        Self { clock: Clock::new(now_ms), hits: 0, flash_ms: 0, phase: Phase::Playing, redraw: Redraw::new(HUD), bar_px: TIME_BAR.w }
    }

    pub fn score(&self) -> u32 {
        self.hits
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn is_over(&self) -> bool {
        matches!(self.phase, Phase::Over { .. })
    }

    /// The bag has just been hit.
    pub fn flashing(&self) -> bool {
        self.flash_ms > 0
    }

    /// The middle of the bag now.
    pub fn position(&self) -> (i32, i32) {
        bag_position(self.clock.played())
    }

    /// The time left, in 1000ths of the game.
    pub fn time_left_permille(&self) -> u32 {
        GAME_MS.saturating_sub(self.clock.played()) * 1000 / GAME_MS
    }

    /// Everything that moves: the rope, the bag and the bracket it hangs from.
    fn bounds(&self) -> Rect {
        let (x, y) = self.position();
        let (x0, x1) = ((x - BAG_RADIUS).min(CENTER_X - 24), (x + BAG_RADIUS).max(CENTER_X + 24));
        Rect::new(x0, ANCHOR_Y - 16, x1 - x0, y + BAG_RADIUS - ANCHOR_Y + 16).inflate(4)
    }

    /// The rectangle to draw again for the next picture, or `None` if nothing changed.
    pub fn dirty_area(&self) -> Option<Rect> {
        self.redraw.area(Some(self.bounds()))
    }

    /// The screen has been drawn: from now on only what changes from here is new.
    pub fn mark_drawn(&mut self) {
        self.redraw.drawn(Some(self.bounds()));
    }

    /// Stop now (the player left): the hits so far count.
    pub fn finish(&mut self, now_ms: u64) {
        if !self.is_over() {
            self.phase = Phase::Over { since_ms: now_ms };
        }
    }

    /// A tap at (x, y), at the host's time `now_ms`: the sound of a hit, or `None`.
    pub fn tap(&mut self, x: i32, y: i32, now_ms: u64) -> Option<&'static str> {
        if self.is_over() {
            return None;
        }
        let (bx, by) = bag_position(self.clock.at(now_ms).min(GAME_MS));
        let (dx, dy) = (x - bx, y - by);
        if dx * dx + dy * dy > HIT_RADIUS * HIT_RADIUS {
            return None;
        }
        self.hits += 1;
        self.flash_ms = FLASH_MS;
        self.redraw.touch();
        self.redraw.hud();
        Some("tap")
    }

    /// Play on up to the host's time `now_ms`.
    pub fn step(&mut self, now_ms: u64) -> Tick {
        if self.is_over() {
            return Tick::default();
        }
        let dt = self.clock.advance(now_ms);
        if dt > 0 {
            self.redraw.touch();
        }
        self.flash_ms = self.flash_ms.saturating_sub(dt);
        // the time bar moves in whole pixels
        let bar_px = TIME_BAR.w * self.time_left_permille() as i32 / 1000;
        if bar_px != self.bar_px {
            self.bar_px = bar_px;
            self.redraw.hud();
        }
        if self.clock.played() >= GAME_MS {
            self.phase = Phase::Over { since_ms: now_ms };
            return Tick { sound: None, finished: true };
        }
        Tick::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at_bag(g: &BagGame) -> (i32, i32) {
        g.position()
    }

    /// Hit the bag every `every_ms` for the whole game; returns the game.
    fn mash(every_ms: u64, aim: impl Fn(&BagGame) -> (i32, i32)) -> BagGame {
        let mut g = BagGame::new(0);
        let mut t = 0;
        while !g.is_over() {
            t += every_ms;
            g.step(t);
            let (x, y) = aim(&g);
            g.tap(x, y, t);
            assert!(t < 20_000);
        }
        g
    }

    #[test]
    fn a_tap_on_the_bag_is_a_hit_and_a_tap_beside_it_is_nothing() {
        let mut g = BagGame::new(0);
        g.step(100);
        let (x, y) = at_bag(&g);
        assert_eq!(g.tap(x + HIT_RADIUS + 5, y, 100), None);
        assert_eq!(g.score(), 0);
        assert_eq!(g.tap(x + 30, y - 30, 100), Some("tap"));
        assert_eq!(g.score(), 1);
        assert!(g.flashing());
        g.step(100 + u64::from(FLASH_MS));
        assert!(!g.flashing());
    }

    #[test]
    fn the_bag_swings_to_both_sides_and_stays_on_the_panel() {
        let positions: Vec<(i32, i32)> = (0..SWING_MS).step_by(10).map(bag_position).collect();
        let (min_x, max_x) = (positions.iter().map(|p| p.0).min().unwrap(), positions.iter().map(|p| p.0).max().unwrap());
        assert!(min_x <= CENTER_X - AMPLITUDE + 1 && max_x >= CENTER_X + AMPLITUDE - 1, "{min_x} {max_x}");
        assert_eq!(bag_position(0).0, CENTER_X);
        assert_eq!(bag_position(SWING_MS), bag_position(0), "it repeats");
        // at the ends it hangs a little higher (a pendulum)
        assert!(positions.iter().map(|p| p.1).min().unwrap() < bag_position(0).1);
        for (x, y) in positions {
            let (dx, dy) = ((x - 233) as f32, (y - 233) as f32);
            assert!((dx * dx + dy * dy).sqrt() + BAG_RADIUS as f32 <= 233.0, "({x}, {y}) sticks out");
        }
    }

    #[test]
    fn the_game_ends_after_ten_seconds_once() {
        let mut g = BagGame::new(0);
        let mut finished = 0;
        let mut t = 0;
        while t < 12_000 {
            t += 33;
            let tick = g.step(t);
            finished += u32::from(tick.finished);
            if t < GAME_MS as u64 - 40 {
                assert!(!g.is_over(), "over at {t}");
            }
        }
        assert!(g.is_over());
        assert_eq!(finished, 1, "reported once only");
        assert!(matches!(g.phase(), Phase::Over { since_ms } if (10_000..10_040).contains(&since_ms)));
        assert_eq!(g.tap(233, 300, t), None, "no hits after the end");
    }

    #[test]
    fn following_the_bag_hits_every_time_and_mashing_the_middle_misses_the_ends() {
        let follow = mash(100, |g| g.position());
        assert_eq!(follow.score(), 99, "ten taps a second until the end, every one a hit");
        let middle = mash(100, |_| (CENTER_X, 320));
        assert!(middle.score() > 40 && middle.score() < 80, "{}", middle.score());
    }

    #[test]
    fn leaving_early_keeps_the_hits_and_ends_the_game() {
        let mut g = BagGame::new(0);
        g.step(200);
        let (x, y) = at_bag(&g);
        g.tap(x, y, 200);
        g.finish(300);
        assert!(g.is_over());
        assert_eq!(g.score(), 1);
        assert!(!g.step(1000).finished);
    }

    #[test]
    fn a_long_pause_is_not_played_through() {
        let mut g = BagGame::new(0);
        g.step(100);
        let left = g.time_left_permille();
        g.step(100 + 3_600_000);
        assert!(!g.is_over());
        assert!(left - g.time_left_permille() < 50);
    }

    #[test]
    fn the_same_inputs_give_the_same_game_however_often_step_is_called() {
        let run = |stride: u64| {
            let mut g = BagGame::new(0);
            let mut t = 0;
            while t < 4000 {
                t += stride;
                g.step(t);
            }
            (g.position(), g.time_left_permille())
        };
        assert_eq!(run(16), run(32));
        assert_eq!(run(16), run(250));
    }

    #[test]
    fn the_dirty_area_covers_the_bag_and_the_rope_before_and_after_each_move() {
        let mut g = BagGame::new(0);
        g.step(33);
        g.mark_drawn();
        let covers = |d: Rect, x: i32, y: i32, r: i32| x - r >= d.x && x + r <= d.x + d.w && y - r >= d.y && y + r <= d.y + d.h;
        let mut prev = g.position();
        for step in 2..60u64 {
            g.step(step * 33);
            let now = g.position();
            let d = g.dirty_area().expect("the bag moved");
            for (x, y) in [prev, now] {
                assert!(covers(d, x, y, BAG_RADIUS), "{:?} not inside {d:?}", (x, y));
            }
            // the rope up to the bracket
            assert!(d.y <= ANCHOR_Y - 8 && d.x <= CENTER_X - 22 && d.x + d.w >= CENTER_X + 22);
            g.mark_drawn();
            prev = now;
        }
        assert_eq!(g.dirty_area(), None, "nothing moved since the last drawing");
    }

    #[test]
    fn the_hud_is_asked_for_when_the_score_or_the_bar_changes() {
        let mut g = BagGame::new(0);
        g.step(10);
        g.mark_drawn();
        let (x, y) = at_bag(&g);
        g.tap(x, y, 10);
        assert!(g.dirty_area().is_some_and(|d| d.x <= HUD.x && d.y <= HUD.y));
    }
}
