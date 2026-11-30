//! What the training games have in common: the game clock, the bookkeeping of what has to be
//! redrawn, a sine without a math library, and [`Session`], the game that runs now.
//!
//! The games are pure logic like [`crate::fishing`]: no pixels (see `render`), no needs (see
//! `Game::train`, which takes the score when the game ends). Time comes in as the host's
//! milliseconds, so the same inputs always give the same game.
use crate::bag::BagGame;
use crate::fishing::{FishGame, Phase};
use crate::layout::Rect;
use crate::meditation::MeditationGame;
use crate::runes::RuneGame;
use murlocgotchi_core::{Rng, Training};

/// A gap longer than this between two calls (the screen was off, the device slept) is not played
/// through: the game just goes on from there.
pub const MAX_GAP_MS: u64 = 500;

/// How much of a game has been played, and the host's time up to which that is known.
#[derive(Debug, Clone, Copy)]
pub struct Clock {
    host_ms: u64,
    played_ms: u32,
}

impl Clock {
    /// A game that starts at the host's time `now_ms`.
    pub fn new(now_ms: u64) -> Self {
        Self { host_ms: now_ms, played_ms: 0 }
    }

    /// Move on to the host's time `now_ms`. Returns the milliseconds of game time that passed; a
    /// pause longer than [`MAX_GAP_MS`] counts as one short moment.
    pub fn advance(&mut self, now_ms: u64) -> u32 {
        let gap = now_ms.saturating_sub(self.host_ms);
        self.host_ms = self.host_ms.max(now_ms);
        let dt = if gap > MAX_GAP_MS { 16 } else { gap as u32 };
        self.played_ms += dt;
        dt
    }

    /// The game time up to the last [`advance`](Self::advance).
    pub fn played(&self) -> u32 {
        self.played_ms
    }

    /// The game time at the host's time `now_ms`, which may be a little past the last advance
    /// (a tap comes between two steps).
    pub fn at(&self, now_ms: u64) -> u32 {
        self.played_ms + now_ms.saturating_sub(self.host_ms).min(MAX_GAP_MS) as u32
    }
}

/// The smallest rectangle that holds both.
pub fn union(a: Rect, b: Rect) -> Rect {
    let (x0, y0) = (a.x.min(b.x), a.y.min(b.y));
    let (x1, y1) = ((a.x + a.w).max(b.x + b.w), (a.y + a.h).max(b.y + b.h));
    Rect::new(x0, y0, x1 - x0, y1 - y0)
}

fn union_opt(a: Option<Rect>, b: Option<Rect>) -> Option<Rect> {
    match (a, b) {
        (Some(a), Some(b)) => Some(union(a, b)),
        (a, b) => a.or(b),
    }
}

/// What has to be drawn again: the moving part where it was and where it is now, and the display
/// of the score when that changed.
#[derive(Debug, Clone, Copy)]
pub struct Redraw {
    /// Where the moving part was when the screen was last drawn.
    drawn: Option<Rect>,
    /// The moving part changed since then.
    touched: bool,
    /// The score, the time bar or the like changed since then.
    hud: bool,
    hud_area: Rect,
}

impl Redraw {
    pub fn new(hud_area: Rect) -> Self {
        Self { drawn: None, touched: true, hud: true, hud_area }
    }

    /// The moving part changed (moved, lit up, ...).
    pub fn touch(&mut self) {
        self.touched = true;
    }

    /// The display of the score changed.
    pub fn hud(&mut self) {
        self.hud = true;
    }

    /// The rectangle for the next picture given where the moving part is now (`now`), or `None` if
    /// nothing changed.
    pub fn area(&self, now: Option<Rect>) -> Option<Rect> {
        let moved = if self.touched { union_opt(self.drawn, now) } else { None };
        union_opt(moved, self.hud.then_some(self.hud_area))
    }

    /// The screen has been drawn with the moving part at `now`.
    pub fn drawn(&mut self, now: Option<Rect>) {
        self.drawn = now;
        self.touched = false;
        self.hud = false;
    }
}

/// A sine for a position in the period in 1000ths (`0..1000` is one full wave, any value counts),
/// from -1 to 1, good to about a thousandth (Bhaskara's approximation; there is no math library).
pub fn sine(permille: u32) -> f32 {
    let p = permille % 1000;
    let (x, sign) = if p < 500 { (p as f32 / 500.0, 1.0) } else { ((p - 500) as f32 / 500.0, -1.0) };
    let h = x * (1.0 - x);
    sign * 16.0 * h / (5.0 - 4.0 * h)
}

/// What a step of a game reports.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tick {
    /// A sound to play (a name in `snd/`).
    pub sound: Option<&'static str>,
    /// The game ended during the step.
    pub finished: bool,
}

/// The game that runs (or shows its results) while a game scene is on.
#[derive(Debug, Clone)]
pub enum Session {
    Fishing(FishGame),
    Bag(BagGame),
    Runes(RuneGame),
    Meditation(MeditationGame),
}

impl Session {
    pub fn kind(&self) -> Training {
        match self {
            Session::Fishing(_) => Training::Fishing,
            Session::Bag(_) => Training::Bag,
            Session::Runes(_) => Training::Runes,
            Session::Meditation(_) => Training::Meditation,
        }
    }

    /// The score the game has now: fish, hits, rounds, taps on the beat.
    pub fn score(&self) -> u32 {
        match self {
            Session::Fishing(g) => g.score(),
            Session::Bag(g) => g.score(),
            Session::Runes(g) => g.score(),
            Session::Meditation(g) => g.score(),
        }
    }

    pub fn phase(&self) -> Phase {
        match self {
            Session::Fishing(g) => g.phase(),
            Session::Bag(g) => g.phase(),
            Session::Runes(g) => g.phase(),
            Session::Meditation(g) => g.phase(),
        }
    }

    pub fn is_over(&self) -> bool {
        matches!(self.phase(), Phase::Over { .. })
    }

    /// Stop now (the player left): what is reached so far counts.
    pub fn finish(&mut self, now_ms: u64) {
        match self {
            Session::Fishing(g) => g.finish(now_ms),
            Session::Bag(g) => g.finish(now_ms),
            Session::Runes(g) => g.finish(now_ms),
            Session::Meditation(g) => g.finish(now_ms),
        }
    }

    /// A tap at (x, y). Returns the sound it earns, if any.
    pub fn tap(&mut self, x: i32, y: i32, now_ms: u64) -> Option<&'static str> {
        match self {
            Session::Fishing(g) => g.tap(x, y).then_some("play"),
            Session::Bag(g) => g.tap(x, y, now_ms),
            Session::Runes(g) => g.tap(x, y),
            Session::Meditation(g) => g.tap(now_ms),
        }
    }

    /// Play on up to the host's time `now_ms`.
    pub fn step<R: Rng + ?Sized>(&mut self, now_ms: u64, rng: &mut R) -> Tick {
        match self {
            Session::Fishing(g) => {
                let s = g.step(now_ms, rng);
                Tick { sound: s.missed.then_some("sad"), finished: s.finished }
            }
            Session::Bag(g) => g.step(now_ms),
            Session::Runes(g) => g.step(now_ms),
            Session::Meditation(g) => g.step(now_ms),
        }
    }

    /// The part of the screen to draw again for the next picture, or `None` if nothing changed.
    pub fn dirty_area(&self) -> Option<Rect> {
        match self {
            Session::Fishing(g) => g.dirty_area(),
            Session::Bag(g) => g.dirty_area(),
            Session::Runes(g) => g.dirty_area(),
            Session::Meditation(g) => g.dirty_area(),
        }
    }

    /// The screen has been drawn: from now on only what changes from here is new.
    pub fn mark_drawn(&mut self) {
        match self {
            Session::Fishing(g) => g.mark_drawn(),
            Session::Bag(g) => g.mark_drawn(),
            Session::Runes(g) => g.mark_drawn(),
            Session::Meditation(g) => g.mark_drawn(),
        }
    }

    /// How often the host should draw the moving part while this game runs.
    pub fn animation_ms(&self) -> u64 {
        match self {
            Session::Fishing(_) | Session::Bag(_) => 33,
            Session::Runes(_) | Session::Meditation(_) => 50,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_counts_the_steps_and_does_not_play_through_a_pause() {
        let mut c = Clock::new(1000);
        assert_eq!(c.advance(1100), 100);
        assert_eq!(c.advance(1100), 0);
        assert_eq!(c.advance(1600), 500);
        assert_eq!(c.advance(3_600_000), 16, "an hour of light sleep is a moment");
        assert_eq!(c.played(), 100 + 500 + 16);
        assert_eq!(c.advance(10), 0, "time never runs backwards");
    }

    #[test]
    fn a_tap_between_two_steps_is_placed_by_the_host_time() {
        let mut c = Clock::new(0);
        c.advance(300);
        assert_eq!(c.at(300), 300);
        assert_eq!(c.at(340), 340);
        assert_eq!(c.at(60_000), 800, "a long gap is not trusted");
    }

    #[test]
    fn the_sine_is_close_to_the_real_one() {
        for p in 0..1000 {
            let real = (p as f32 / 1000.0 * core::f32::consts::TAU).sin();
            assert!((sine(p) - real).abs() < 0.0035, "{p}: {} against {real}", sine(p));
        }
        assert_eq!(sine(0), 0.0);
        assert!((sine(250) - 1.0).abs() < 1e-6 && (sine(750) + 1.0).abs() < 1e-6);
        assert_eq!(sine(1250), sine(250), "it repeats");
    }

    #[test]
    fn the_redraw_area_is_the_union_of_where_it_was_and_where_it_is_plus_the_display() {
        let hud = Rect::new(0, 0, 10, 10);
        let mut r = Redraw::new(hud);
        let a = Rect::new(100, 100, 20, 20);
        let b = Rect::new(110, 130, 20, 20);
        r.drawn(Some(a));
        assert_eq!(r.area(Some(a)), None, "nothing changed");
        r.touch();
        assert_eq!(r.area(Some(b)), Some(Rect::new(100, 100, 30, 50)));
        r.hud();
        assert_eq!(r.area(Some(b)), Some(Rect::new(0, 0, 130, 150)));
        r.drawn(Some(b));
        r.hud();
        assert_eq!(r.area(Some(b)), Some(hud), "only the display changed");
    }
}
