//! The training game "meditation" (spirit): a circle breathes in a steady rhythm, tap when it
//! fills the ring. A tap within [`WINDOW_MS`] of a beat is a hit in rhythm; one tap per beat: a
//! second tap at the same beat spoils it (so mashing the screen scores little).
//!
//! Pure game logic like [`crate::fishing`]: there is no random number in it, the beats are at
//! fixed times. The beat, the window and the stumble after a stray tap are ours ("new" in
//! `docs/planung/10-spielwerte-phase-2.md`, section "Trainingsspiele: Umsetzung").
use crate::fishing::{Phase, HUD, TIME_BAR};
use crate::layout::{Rect, CENTER_X};
use crate::training::{Clock, Redraw, Tick};

/// One beat every this many ms (new: "about one a second").
pub const BEAT_MS: u32 = 1000;
/// The number of beats: 15 in the 15 seconds of the approved game.
pub const BEATS: u32 = 15;
/// The first beat comes after this long, so the player sees the circle breathe once first (new).
pub const FIRST_BEAT_MS: u32 = 1000;
/// A tap this close to a beat counts (the approved value, plus and minus).
pub const WINDOW_MS: u32 = 250;
/// After a stray tap (outside every window, or a second one at the same beat) taps are ignored
/// for this long (new).
pub const STRAY_LOCK_MS: u32 = 400;
/// The game ends when the window of the last beat has closed.
pub const GAME_MS: u32 = FIRST_BEAT_MS + (BEATS - 1) * BEAT_MS + WINDOW_MS;
/// How long the ring shows whether the last tap was right.
pub const FEEDBACK_MS: u32 = 300;

/// The middle of the circle.
pub const CENTER_Y: i32 = 270;
/// The circle breathes between these radii; it fills the ring at the beat.
pub const R_MIN: i32 = 40;
pub const R_MAX: i32 = 96;
/// The dotted ring around the circle.
pub const RING_R: i32 = R_MAX + 14;

/// The radius of the circle `played_ms` into the game: smallest halfway between two beats, largest
/// at a beat.
pub fn pulse_radius(played_ms: u32) -> i32 {
    let phase = (played_ms + BEAT_MS - FIRST_BEAT_MS % BEAT_MS) % BEAT_MS;
    let d = phase.min(BEAT_MS - phase) as f32 / (BEAT_MS as f32 / 2.0);
    let u = 1.0 - d;
    R_MIN + ((R_MAX - R_MIN) as f32 * u * u * (3.0 - 2.0 * u)) as i32
}

/// The beat a time belongs to: its number and how far (ms) the time is from it, or `None` before
/// the first window.
fn nearest_beat(played_ms: u32) -> Option<(u32, u32)> {
    let t = played_ms as i32 - FIRST_BEAT_MS as i32;
    if t < -(WINDOW_MS as i32) {
        return None;
    }
    let k = ((t + BEAT_MS as i32 / 2).div_euclid(BEAT_MS as i32)).clamp(0, BEATS as i32 - 1);
    Some((k as u32, (t - k * BEAT_MS as i32).unsigned_abs()))
}

/// What the ring shows about the last tap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feedback {
    None,
    /// A hit in rhythm.
    Good,
    /// A stray tap.
    Stray,
}

#[derive(Debug, Clone)]
pub struct MeditationGame {
    clock: Clock,
    hits: u32,
    /// The last beat that was tapped, and whether a second tap spoiled it.
    last_hit: Option<u32>,
    spoiled: bool,
    /// Taps before this time (game ms) are ignored.
    lock_until: u32,
    feedback: Feedback,
    feedback_ms: u32,
    phase: Phase,
    redraw: Redraw,
    bar_px: i32,
}

impl MeditationGame {
    /// A new game starting at the host's time `now_ms`.
    pub fn new(now_ms: u64) -> Self {
        Self {
            clock: Clock::new(now_ms),
            hits: 0,
            last_hit: None,
            spoiled: false,
            lock_until: 0,
            feedback: Feedback::None,
            feedback_ms: 0,
            phase: Phase::Playing,
            redraw: Redraw::new(HUD),
            bar_px: TIME_BAR.w,
        }
    }

    /// The taps on the beat.
    pub fn score(&self) -> u32 {
        self.hits
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn is_over(&self) -> bool {
        matches!(self.phase, Phase::Over { .. })
    }

    pub fn feedback(&self) -> Feedback {
        self.feedback
    }

    /// The radius of the circle now.
    pub fn radius(&self) -> i32 {
        pulse_radius(self.clock.played())
    }

    /// The game time in ms (for the tests and the simulator).
    pub fn played_ms(&self) -> u32 {
        self.clock.played()
    }

    /// The time left, in 1000ths of the game.
    pub fn time_left_permille(&self) -> u32 {
        GAME_MS.saturating_sub(self.clock.played()) * 1000 / GAME_MS
    }

    /// The circle, and the ring while it shows a reaction.
    fn bounds(&self) -> Rect {
        let r = if self.feedback == Feedback::None { self.radius() } else { RING_R } + 6;
        Rect::new(CENTER_X - r, CENTER_Y - r, 2 * r, 2 * r)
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

    /// A tap at the host's time `now_ms` (the place does not matter): the sound of a hit, or of a
    /// stray tap, or `None` while the player stumbles.
    pub fn tap(&mut self, now_ms: u64) -> Option<&'static str> {
        if self.is_over() {
            return None;
        }
        let t = self.clock.at(now_ms);
        if t < self.lock_until {
            return None;
        }
        self.redraw.touch();
        self.feedback_ms = FEEDBACK_MS;
        match nearest_beat(t) {
            Some((k, dist)) if dist <= WINDOW_MS && self.last_hit != Some(k) => {
                self.last_hit = Some(k);
                self.spoiled = false;
                self.hits += 1;
                self.feedback = Feedback::Good;
                self.redraw.hud();
                Some("caress")
            }
            near => {
                // a second tap at a beat that was hit takes the hit away
                if matches!(near, Some((k, dist)) if dist <= WINDOW_MS && self.last_hit == Some(k)) && !self.spoiled {
                    self.spoiled = true;
                    self.hits -= 1;
                    self.redraw.hud();
                }
                self.lock_until = t + STRAY_LOCK_MS;
                self.feedback = Feedback::Stray;
                Some("error")
            }
        }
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
        if self.feedback != Feedback::None {
            self.feedback_ms = self.feedback_ms.saturating_sub(dt);
            if self.feedback_ms == 0 {
                self.feedback = Feedback::None;
            }
        }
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

    /// A game and the host time it has been played up to; the host calls `step` often, so the
    /// helpers go there in steps of at most 100 ms.
    struct Rig {
        g: MeditationGame,
        t: u64,
    }

    impl Rig {
        fn new() -> Self {
            Rig { g: MeditationGame::new(0), t: 0 }
        }

        /// Play on to the host time `to`; returns how often the game reported its end.
        fn to(&mut self, to: u64) -> u32 {
            let mut finished = 0;
            while self.t < to {
                self.t = (self.t + 100).min(to);
                finished += u32::from(self.g.step(self.t).finished);
            }
            finished
        }

        fn tap(&mut self) -> Option<&'static str> {
            self.g.tap(self.t)
        }
    }

    fn beat_time(k: u32) -> u64 {
        u64::from(FIRST_BEAT_MS + k * BEAT_MS)
    }

    #[test]
    fn the_circle_is_biggest_at_a_beat_and_smallest_halfway_between() {
        assert_eq!(pulse_radius(FIRST_BEAT_MS), R_MAX);
        assert_eq!(pulse_radius(FIRST_BEAT_MS + BEAT_MS), R_MAX);
        assert_eq!(pulse_radius(FIRST_BEAT_MS + BEAT_MS / 2), R_MIN);
        assert_eq!(pulse_radius(0), R_MAX, "the beat before the first one");
        for t in (0..GAME_MS).step_by(7) {
            assert!((R_MIN..=R_MAX).contains(&pulse_radius(t)), "{t}");
        }
        assert!(pulse_radius(FIRST_BEAT_MS + 100) < pulse_radius(FIRST_BEAT_MS + 50));
    }

    #[test]
    fn a_tap_within_a_quarter_second_of_a_beat_is_a_hit_in_rhythm() {
        for offset in [-250i64, -100, 0, 100, 250] {
            let mut r = Rig::new();
            r.to(beat_time(3).saturating_add_signed(offset));
            assert_eq!(r.tap(), Some("caress"), "offset {offset}");
            assert_eq!(r.g.score(), 1, "offset {offset}");
            assert_eq!(r.g.feedback(), Feedback::Good);
        }
    }

    #[test]
    fn a_tap_further_away_is_a_stray_tap_and_gives_nothing() {
        for offset in [-251i64, -400, -500, 251, 400, 500] {
            let mut r = Rig::new();
            r.to(beat_time(3).saturating_add_signed(offset));
            assert_eq!(r.tap(), Some("error"), "offset {offset}");
            assert_eq!(r.g.score(), 0, "offset {offset}");
            assert_eq!(r.g.feedback(), Feedback::Stray);
        }
    }

    #[test]
    fn a_second_tap_at_the_same_beat_spoils_it_and_a_third_changes_nothing() {
        let mut r = Rig::new();
        r.to(beat_time(1) - 100);
        assert_eq!(r.tap(), Some("caress"));
        assert_eq!(r.g.score(), 1);
        r.to(beat_time(1) + 100);
        assert_eq!(r.tap(), Some("error"));
        assert_eq!(r.g.score(), 0, "the hit is taken back");
        r.to(beat_time(1) + 240);
        assert_eq!(r.tap(), None, "the player stumbles");
        r.to(beat_time(1) + 249);
        r.to(beat_time(1) + 250);
        assert_eq!(r.g.score(), 0, "only once");
        // the next beat counts again
        r.to(beat_time(2));
        assert_eq!(r.tap(), Some("caress"));
        assert_eq!(r.g.score(), 1);
    }

    #[test]
    fn a_stray_tap_makes_the_player_stumble_for_a_moment() {
        let mut r = Rig::new();
        r.to(500); // before the first window opens
        assert_eq!(r.tap(), Some("error"));
        r.to(500 + u64::from(STRAY_LOCK_MS) - 1);
        assert_eq!(r.tap(), None, "ignored while stumbling");
        r.to(beat_time(0));
        assert_eq!(r.tap(), Some("caress"));
    }

    #[test]
    fn tapping_on_every_beat_gets_fifteen_and_the_game_ends_after_the_last_window() {
        let mut r = Rig::new();
        let mut finished = 0;
        for k in 0..BEATS {
            finished += r.to(beat_time(k));
            assert_eq!(r.tap(), Some("caress"), "beat {k}");
        }
        assert_eq!(r.g.score(), 15);
        assert!(!r.g.is_over(), "the window of the last beat is still open");
        finished += r.to(beat_time(BEATS - 1) + u64::from(WINDOW_MS));
        assert!(r.g.is_over());
        finished += r.to(beat_time(BEATS - 1) + 2000);
        assert_eq!(finished, 1, "reported once only");
        assert_eq!(r.tap(), None, "no taps after the end");
    }

    #[test]
    fn mashing_the_screen_scores_less_than_half_of_the_beats() {
        for every in [50u64, 100, 130, 170, 230] {
            let mut r = Rig::new();
            while !r.g.is_over() {
                r.to(r.t + every);
                r.tap();
            }
            assert!(r.g.score() <= 6, "every {every} ms: {}", r.g.score());
        }
    }

    #[test]
    fn tapping_twice_a_second_between_the_beats_does_not_hurt() {
        // a tap on each beat and one halfway: the half ones are stray but only stumble for a moment
        let mut r = Rig::new();
        for k in 0..BEATS {
            r.to(beat_time(k));
            r.tap();
            r.to(beat_time(k) + 500);
            r.tap();
        }
        assert_eq!(r.g.score(), 15);
    }

    #[test]
    fn leaving_early_keeps_the_hits() {
        let mut r = Rig::new();
        r.to(beat_time(0));
        r.tap();
        r.g.finish(r.t + 10);
        assert!(r.g.is_over() && r.g.score() == 1);
        assert!(!r.g.step(10_000).finished);
    }

    #[test]
    fn a_long_pause_is_not_played_through() {
        let mut r = Rig::new();
        r.to(100);
        r.g.step(100 + 3_600_000);
        assert!(!r.g.is_over());
        assert!(r.g.played_ms() < 200);
    }

    #[test]
    fn the_dirty_area_covers_the_circle_before_and_after_each_move_and_the_ring_while_it_shows_a_reaction() {
        let mut g = MeditationGame::new(0);
        g.step(33);
        g.mark_drawn();
        let covers = |d: Rect, r: i32| CENTER_X - r >= d.x && CENTER_X + r <= d.x + d.w && CENTER_Y - r >= d.y && CENTER_Y + r <= d.y + d.h;
        let mut prev = g.radius();
        for step in 2..90u64 {
            g.step(step * 33);
            let d = g.dirty_area().expect("the circle moved");
            assert!(covers(d, prev) && covers(d, g.radius()));
            if step == 40 {
                g.tap(step * 33);
                assert!(g.dirty_area().is_some_and(|d| covers(d, RING_R)), "the ring flashes");
            }
            g.mark_drawn();
            prev = g.radius();
        }
    }

    #[test]
    fn the_ring_and_the_circle_stay_inside_the_round_panel() {
        let top = CENTER_Y - RING_R - 6;
        let bottom = CENTER_Y + RING_R + 6;
        for (x, y) in [(CENTER_X, top), (CENTER_X, bottom), (CENTER_X - RING_R, CENTER_Y), (CENTER_X + RING_R, CENTER_Y)] {
            let (dx, dy) = ((x - 233) as f32, (y - 233) as f32);
            assert!((dx * dx + dy * dy).sqrt() <= 233.0, "({x}, {y})");
        }
        // under the display of the score and the time bar
        assert!(top > HUD.y + HUD.h);
    }
}
