//! The mini game "catch fish": a fish jumps out of the water, tap it before it falls back.
//!
//! Pure game logic, no pixels (see `render`) and no needs (see `Game::play_result`, which takes the
//! score when the game ends). One fish at a time keeps the part of the screen that has to be redrawn
//! small. The game ends after [`GAME_MS`] of play or after [`MAX_MISSES`] fish that got away,
//! whichever comes first. Time moves in fixed steps of [`STEP_MS`], so the same inputs always give the
//! same game, however often the host calls [`FishGame::step`].
use crate::layout::{Rect, CENTER_X, ICON};
use murlocgotchi_core::Rng;

/// The length of a game.
pub const GAME_MS: u32 = 20_000;
/// The game ends when this many fish got away.
pub const MAX_MISSES: u8 = 3;
/// The y of the water surface; the fish jump from below it and fall back into it.
pub const WATER_Y: i32 = 396;
/// A tap closer than this to the middle of the fish catches it (the fish is 48 px, a finger is not).
pub const HIT_RADIUS: i32 = 56;
/// The results stay on screen at least this long before a tap closes them (so a tap that
/// caught the last fish does not skip them), and at most [`RESULT_MS`].
pub const RESULT_GUARD_MS: u64 = 800;
pub const RESULT_MS: u64 = 6000;
/// How long the heart of a catch stays.
const EFFECT_MS: u32 = 400;

/// One step of the simulation.
const STEP_MS: u64 = 16;
/// A gap longer than this between two calls (the screen was off, the device slept) is not played
/// through: the game just goes on from there.
const MAX_GAP_MS: u64 = 500;
/// Gravity in pixels per ms², and the speed of the jump (up) in pixels per ms: it climbs 160 to 290 px.
const GRAVITY: f32 = 0.0011;
const JUMP_MIN: u32 = 60;
const JUMP_SPAN: u32 = 21;
/// The fish starts this far below the surface (out of sight).
const START_DEPTH: i32 = 34;
/// It has got away when it has sunk this far below the surface.
const SUNK: i32 = 28;

/// The part of the top of the screen with the score, the time bar and the misses.
pub const HUD: Rect = Rect::new(CENTER_X - 100, 30, 200, 96);
/// The time bar inside it.
pub const TIME_BAR: Rect = Rect::new(CENTER_X - 90, 92, 180, 10);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fish {
    pub x: f32,
    pub y: f32,
    vx: f32,
    vy: f32,
}

impl Fish {
    /// Where the picture of the fish goes (its middle is (x, y)).
    pub fn icon_rect(&self) -> Rect {
        Rect::new(self.x as i32 - ICON / 2, self.y as i32 - ICON / 2, ICON, ICON)
    }

    /// Everything the fish can touch while it is drawn: a little more than the picture.
    fn dirty_rect(&self) -> Rect {
        self.icon_rect().inflate(6)
    }
}

/// The heart that shows where a fish was caught; it rises a little.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Catch {
    pub x: i32,
    pub y: i32,
    /// How long it has been there, in ms.
    pub age_ms: u32,
}

impl Catch {
    pub fn icon_rect(&self) -> Rect {
        let rise = (self.age_ms / 20) as i32;
        Rect::new(self.x - ICON / 2, self.y - ICON / 2 - rise, ICON, ICON)
    }

    /// The area the heart covers over its whole life.
    fn dirty_rect(&self) -> Rect {
        let rise = (EFFECT_MS / 20) as i32;
        Rect::new(self.x - ICON / 2 - 6, self.y - ICON / 2 - rise - 6, ICON + 12, ICON + rise + 12)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Playing,
    /// The game is over; the results show since this time (ms of the host's counter).
    Over { since_ms: u64 },
}

/// What happened during a [`FishGame::step`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Steps {
    /// A fish got away.
    pub missed: bool,
    /// The game ended.
    pub finished: bool,
}

#[derive(Debug, Clone)]
pub struct FishGame {
    /// The host's time up to which the game has been played.
    clock_ms: u64,
    played_ms: u32,
    score: u32,
    misses: u8,
    fish: Option<Fish>,
    /// Time until the next fish jumps.
    wait_ms: u32,
    catch: Option<Catch>,
    phase: Phase,
    /// What moved since the screen was last drawn (the fish where it was and where it is, the
    /// heart), as one rectangle; `None` if nothing did.
    dirty: Option<Rect>,
    /// The score, the misses or the time bar changed since then.
    hud_dirty: bool,
    /// The width of the filled part of the time bar when it was last drawn, in pixels.
    bar_px: i32,
}

fn union(a: Rect, b: Rect) -> Rect {
    let (x0, y0) = (a.x.min(b.x), a.y.min(b.y));
    let (x1, y1) = ((a.x + a.w).max(b.x + b.w), (a.y + a.h).max(b.y + b.h));
    Rect::new(x0, y0, x1 - x0, y1 - y0)
}

impl FishGame {
    /// A new game starting at the host's time `now_ms`; the first fish comes after a moment.
    pub fn new(now_ms: u64) -> Self {
        Self {
            clock_ms: now_ms,
            played_ms: 0,
            score: 0,
            misses: 0,
            fish: None,
            wait_ms: 700,
            catch: None,
            phase: Phase::Playing,
            dirty: None,
            hud_dirty: true,
            bar_px: TIME_BAR.w,
        }
    }

    fn mark(&mut self, r: Rect) {
        self.dirty = Some(self.dirty.map_or(r, |d| union(d, r)));
    }

    pub fn score(&self) -> u32 {
        self.score
    }

    pub fn misses(&self) -> u8 {
        self.misses
    }

    pub fn fish(&self) -> Option<&Fish> {
        self.fish.as_ref()
    }

    pub fn catch(&self) -> Option<&Catch> {
        self.catch.as_ref()
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn is_over(&self) -> bool {
        matches!(self.phase, Phase::Over { .. })
    }

    /// The time left, in 1000ths of the game.
    pub fn time_left_permille(&self) -> u32 {
        GAME_MS.saturating_sub(self.played_ms) * 1000 / GAME_MS
    }

    /// The rectangle to draw again for the next picture, or `None` if nothing changed: the fish where
    /// it was and where it is, the heart, and the score, the time bar and the misses when they
    /// changed (the time bar every 110 ms or so).
    pub fn dirty_area(&self) -> Option<Rect> {
        match (self.dirty, self.hud_dirty) {
            (d, false) => d,
            (Some(d), true) => Some(union(d, HUD)),
            (None, true) => Some(HUD),
        }
    }

    /// The screen has been drawn: from now on only what changes from here is new. What is on the
    /// screen now (the fish, the heart) is what the next picture has to erase.
    pub fn mark_drawn(&mut self) {
        self.dirty = None;
        self.hud_dirty = false;
        if let Some(r) = self.fish.as_ref().map(Fish::dirty_rect) {
            self.mark(r);
        }
        if let Some(r) = self.catch.as_ref().map(Catch::dirty_rect) {
            self.mark(r);
        }
    }

    /// Stop now (the player left): what is caught so far counts.
    pub fn finish(&mut self, now_ms: u64) {
        if !self.is_over() {
            self.end(now_ms);
        }
    }

    fn end(&mut self, now_ms: u64) {
        if let Some(f) = self.fish.take() {
            self.mark(f.dirty_rect());
        }
        self.phase = Phase::Over { since_ms: now_ms };
    }

    /// A tap at (x, y): true if it caught the fish.
    pub fn tap(&mut self, x: i32, y: i32) -> bool {
        if self.is_over() {
            return false;
        }
        let Some(f) = self.fish else { return false };
        let (dx, dy) = (x - f.x as i32, y - f.y as i32);
        if dx * dx + dy * dy > HIT_RADIUS * HIT_RADIUS {
            return false;
        }
        self.mark(f.dirty_rect());
        self.fish = None;
        self.score += 1;
        self.hud_dirty = true;
        let c = Catch { x: f.x as i32, y: f.y as i32, age_ms: 0 };
        self.mark(c.dirty_rect());
        self.catch = Some(c);
        self.wait_ms = 350;
        true
    }

    /// Play on up to the host's time `now_ms`.
    pub fn step<R: Rng + ?Sized>(&mut self, now_ms: u64, rng: &mut R) -> Steps {
        let mut out = Steps::default();
        if self.is_over() {
            return out;
        }
        if now_ms.saturating_sub(self.clock_ms) > MAX_GAP_MS {
            self.clock_ms = now_ms.saturating_sub(STEP_MS);
        }
        while self.clock_ms + STEP_MS <= now_ms && !self.is_over() {
            self.clock_ms += STEP_MS;
            self.tick(rng, &mut out);
            if self.is_over() {
                out.finished = true;
            }
        }
        out
    }

    /// One fixed step.
    fn tick<R: Rng + ?Sized>(&mut self, rng: &mut R, out: &mut Steps) {
        self.played_ms += STEP_MS as u32;

        if let Some(c) = self.catch.as_mut() {
            c.age_ms += STEP_MS as u32;
            if c.age_ms >= EFFECT_MS {
                self.catch = None; // its area is already in `dirty` from the start
            }
        }

        // the game runs faster the more fish are caught: up to one and a half times
        let speed = (1000 + self.score.min(10) * 50) as f32 / 1000.0;
        let dt = STEP_MS as f32 * speed;
        let mut moved = None;
        if let Some(f) = self.fish.as_mut() {
            let before = f.dirty_rect();
            f.vy += GRAVITY * dt;
            f.x += f.vx * dt;
            f.y += f.vy * dt;
            moved = Some(union(before, f.dirty_rect()));
            if f.vy > 0.0 && f.y > (WATER_Y + SUNK) as f32 {
                self.fish = None;
                self.misses += 1;
                self.hud_dirty = true;
                self.wait_ms = 700;
                out.missed = true;
            }
        } else if self.wait_ms > STEP_MS as u32 {
            self.wait_ms -= STEP_MS as u32;
        } else if self.played_ms < GAME_MS && self.misses < MAX_MISSES {
            let vy = (JUMP_MIN + rng.below(JUMP_SPAN)) as f32 / 100.0;
            let vx = (rng.below(71) as f32 - 35.0) / 1000.0;
            let f = Fish { x: (150 + rng.below(167)) as f32, y: (WATER_Y + START_DEPTH) as f32, vx, vy: -vy };
            self.mark(f.dirty_rect());
            self.fish = Some(f);
        }

        if let Some(r) = moved {
            self.mark(r);
        }

        // the time bar moves in whole pixels
        let bar_px = TIME_BAR.w * self.time_left_permille() as i32 / 1000;
        if bar_px != self.bar_px {
            self.bar_px = bar_px;
            self.hud_dirty = true;
        }
        if self.played_ms >= GAME_MS || self.misses >= MAX_MISSES {
            self.end(self.clock_ms);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use murlocgotchi_core::XorShift32;

    /// Play until the first fish is in the air; returns the game and the time.
    fn until_fish(rng: &mut XorShift32) -> (FishGame, u64) {
        let mut g = FishGame::new(0);
        let mut t = 0;
        while g.fish().is_none() {
            t += 16;
            g.step(t, rng);
            assert!(t < 5000, "no fish came");
        }
        (g, t)
    }

    #[test]
    fn a_fish_jumps_after_a_moment_and_stays_inside_the_round_panel() {
        let mut rng = XorShift32::new(1);
        let (mut g, mut t) = until_fish(&mut rng);
        let f = *g.fish().unwrap();
        assert!(f.y > WATER_Y as f32, "it starts under water");
        while g.fish().is_some() {
            t += 16;
            g.step(t, &mut rng);
            if let Some(f) = g.fish() {
                let (dx, dy) = (f.x - 233.0, f.y - 233.0);
                assert!(dx * dx + dy * dy < 233.0 * 233.0, "outside the panel at {} {}", f.x, f.y);
                assert!(f.y > 60.0, "it must stay below the display of the score");
            }
        }
    }

    #[test]
    fn a_tap_on_the_fish_catches_it_and_a_tap_beside_it_does_not() {
        let mut rng = XorShift32::new(2);
        let (mut g, _) = until_fish(&mut rng);
        let f = *g.fish().unwrap();
        assert!(!g.tap(f.x as i32 + HIT_RADIUS + 5, f.y as i32));
        assert_eq!(g.score(), 0);
        assert!(g.fish().is_some());
        assert!(g.tap(f.x as i32 + 20, f.y as i32 - 20));
        assert_eq!(g.score(), 1);
        assert!(g.fish().is_none() && g.catch().is_some());
        assert!(!g.tap(f.x as i32, f.y as i32), "nothing left to catch");
    }

    #[test]
    fn a_fish_that_sinks_back_counts_as_a_miss() {
        let mut rng = XorShift32::new(3);
        let (mut g, mut t) = until_fish(&mut rng);
        let mut missed = false;
        while g.fish().is_some() {
            t += 16;
            missed |= g.step(t, &mut rng).missed;
        }
        assert!(missed);
        assert_eq!((g.misses(), g.score()), (1, 0));
    }

    #[test]
    fn three_misses_end_the_game() {
        let mut rng = XorShift32::new(4);
        let mut g = FishGame::new(0);
        let mut finished = false;
        let mut t = 0;
        while !g.is_over() {
            t += 16;
            finished |= g.step(t, &mut rng).finished;
            assert!(t < GAME_MS as u64, "should have ended by misses");
        }
        assert!(finished);
        assert_eq!(g.misses(), MAX_MISSES);
        assert!(g.fish().is_none());
        assert!(matches!(g.phase(), Phase::Over { .. }));
    }

    #[test]
    fn the_clock_ends_the_game_when_every_fish_is_caught() {
        let mut rng = XorShift32::new(5);
        let mut g = FishGame::new(0);
        let mut t = 0;
        while !g.is_over() {
            t += 16;
            if let Some(f) = g.fish().copied() {
                g.tap(f.x as i32, f.y as i32);
            }
            g.step(t, &mut rng);
            assert!(t < 40_000);
        }
        assert_eq!(g.misses(), 0);
        assert!(t >= GAME_MS as u64 && t < GAME_MS as u64 + 100, "ended at {t}");
        // tapped the moment each fish shows: a fish every 0.4 s or so
        assert!(g.score() > 20, "score {}", g.score());
    }

    #[test]
    fn the_same_inputs_give_the_same_game_however_often_step_is_called() {
        let run = |stride: u64| {
            let mut rng = XorShift32::new(9);
            let mut g = FishGame::new(0);
            let mut t = 0;
            while t < 6400 {
                t += stride;
                g.step(t, &mut rng);
            }
            (g.fish().map(|f| (f.x as i32, f.y as i32)), g.misses(), g.time_left_permille())
        };
        assert_eq!(run(16), run(32));
        assert_eq!(run(16), run(160));
    }

    #[test]
    fn a_long_pause_is_not_played_through() {
        let mut rng = XorShift32::new(6);
        let (mut g, t) = until_fish(&mut rng);
        let left = g.time_left_permille();
        g.step(t + 3_600_000, &mut rng); // an hour of light sleep
        assert!(!g.is_over());
        assert!(left - g.time_left_permille() < 50, "time must not run while the device sleeps");
    }

    #[test]
    fn leaving_early_ends_the_game_and_keeps_the_score() {
        let mut rng = XorShift32::new(7);
        let (mut g, t) = until_fish(&mut rng);
        let f = *g.fish().unwrap();
        g.tap(f.x as i32, f.y as i32);
        g.finish(t);
        assert!(g.is_over());
        assert_eq!(g.score(), 1);
        assert!(!g.step(t + 1000, &mut rng).finished, "reported once only");
    }

    #[test]
    fn the_dirty_area_covers_the_fish_before_and_after_each_move() {
        let mut rng = XorShift32::new(8);
        let (mut g, mut t) = until_fish(&mut rng);
        g.mark_drawn();
        let mut prev = g.fish().unwrap().icon_rect();
        for _ in 0..40 {
            t += 16;
            g.step(t, &mut rng);
            let Some(f) = g.fish() else { break };
            let (d, now) = (g.dirty_area().expect("the fish moved"), f.icon_rect());
            for r in [prev, now] {
                assert!(r.x >= d.x && r.y >= d.y && r.x + r.w <= d.x + d.w && r.y + r.h <= d.y + d.h, "{r:?} not inside {d:?}");
            }
            g.mark_drawn();
            prev = now;
        }
    }

    #[test]
    fn the_hud_and_every_area_stay_inside_the_round_panel() {
        let on_panel = |x: i32, y: i32| (x - 233) * (x - 233) + (y - 233) * (y - 233) <= 233 * 233;
        for r in [HUD, TIME_BAR] {
            for (x, y) in [(r.x, r.y), (r.x + r.w - 1, r.y), (r.x, r.y + r.h - 1), (r.x + r.w - 1, r.y + r.h - 1)] {
                assert!(on_panel(x, y), "{r:?} sticks out at ({x}, {y})");
            }
        }
        const { assert!(TIME_BAR.y >= HUD.y && TIME_BAR.y + TIME_BAR.h <= HUD.y + HUD.h) };
    }
}
