//! The training game "rune memory" (intellect), a game of Simon says: four runes light up one
//! after the other, repeat them in the same order. Each round adds one rune to the row; nine
//! rounds are the most, a mistake ends the game. The score is the number of rounds completed.
//!
//! Pure game logic like [`crate::fishing`]: the nine runes of a game are rolled when it starts,
//! the rest follows from the time. The times and the four shapes are ours ("new" in
//! `docs/planung/10-spielwerte-phase-2.md`, section "Trainingsspiele: Umsetzung").
use crate::fishing::{Phase, HUD};
use crate::layout::{Rect, CENTER_X};
use crate::training::{Clock, Redraw, Tick};
use murlocgotchi_core::Rng;

/// The rounds of a game; the row has this many runes at the end.
pub const ROUNDS: usize = 9;
/// The calm before the first row is shown.
pub const INTRO_MS: u32 = 700;
/// A rune of the row is lit this long, then dark for [`GAP_MS`] before the next one.
pub const LIT_MS: u32 = 450;
pub const GAP_MS: u32 = 180;
/// The pause after a completed round, before the longer row is shown.
pub const PAUSE_MS: u32 = 800;
/// A rune the player tapped stays lit this long.
pub const ECHO_MS: u32 = 220;
/// After a mistake the wrong and the right rune show this long, then the results.
pub const FAIL_MS: u32 = 1100;
/// The player has this long for the next tap; then the game counts it as a mistake.
pub const IDLE_MS: u32 = 8000;

/// The four runes sit in a square of two by two tiles.
pub const TILE: i32 = 108;
const TILE_GAP: i32 = 12;
const TILES_X: i32 = CENTER_X - TILE - TILE_GAP / 2;
const TILES_Y: i32 = 160;

/// The tile of rune `i` (0 to 3): 0 and 1 above, 2 and 3 below.
pub fn tile(i: usize) -> Rect {
    Rect::new(TILES_X + (i as i32 % 2) * (TILE + TILE_GAP), TILES_Y + (i as i32 / 2) * (TILE + TILE_GAP), TILE, TILE)
}

/// The line that tells what the player is to do, over the tiles.
pub const HINT: Rect = Rect::new(CENTER_X - 110, 122, 220, 24);
/// Everything that changes while the game runs besides the score: the hint and the tiles.
pub const FIELD: Rect = Rect::new(105, 120, 256, 272);

/// Which rune a tap at (x, y) is meant for: the tile it lands on, a little bigger than drawn.
pub fn tile_at(x: i32, y: i32) -> Option<u8> {
    (0..4).find(|&i| tile(i).inflate(6).contains(x, y)).map(|i| i as u8)
}

/// What the game is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// The calm before the first round.
    Intro,
    /// Showing the row: the rune with this index of the row is lit or in its gap.
    Show { index: usize },
    /// The player repeats the row; `pos` runes are done.
    Input { pos: usize },
    /// A round is completed; the next one starts soon.
    Pause,
    /// A mistake (a wrong rune, or none for being too slow): the right rune shows.
    Failed { wrong: Option<u8>, right: u8 },
}

#[derive(Debug, Clone)]
pub struct RuneGame {
    clock: Clock,
    /// The runes of the whole game (each 0 to 3); round n shows the first n.
    row: [u8; ROUNDS],
    /// The length of the row in this round: 1 to [`ROUNDS`].
    round: usize,
    completed: u32,
    stage: Stage,
    /// Time in the stage, in ms.
    t: u32,
    /// Time since the last tap of the player, in ms.
    idle_ms: u32,
    lit: Option<u8>,
    echo_ms: u32,
    phase: Phase,
    redraw: Redraw,
}

impl RuneGame {
    /// A new game starting at the host's time `now_ms`; the runes are rolled now.
    pub fn new<R: Rng + ?Sized>(now_ms: u64, rng: &mut R) -> Self {
        let mut row = [0; ROUNDS];
        for r in &mut row {
            *r = rng.below(4) as u8;
        }
        Self { clock: Clock::new(now_ms), row, round: 1, completed: 0, stage: Stage::Intro, t: 0, idle_ms: 0, lit: None, echo_ms: 0, phase: Phase::Playing, redraw: Redraw::new(HUD) }
    }

    /// The rounds completed.
    pub fn score(&self) -> u32 {
        self.completed
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn is_over(&self) -> bool {
        matches!(self.phase, Phase::Over { .. })
    }

    pub fn stage(&self) -> Stage {
        self.stage
    }

    /// The rune that is lit now, if any.
    pub fn lit(&self) -> Option<u8> {
        self.lit
    }

    /// The number of the round that runs (1 to [`ROUNDS`]).
    pub fn round(&self) -> usize {
        self.round
    }

    /// The rune the player is to tap next, while it is the player's turn.
    pub fn expected(&self) -> Option<u8> {
        match self.stage {
            Stage::Input { pos } if !self.is_over() => Some(self.row[pos]),
            _ => None,
        }
    }

    /// The rectangle to draw again for the next picture, or `None` if nothing changed.
    pub fn dirty_area(&self) -> Option<Rect> {
        self.redraw.area(Some(FIELD))
    }

    /// The screen has been drawn: from now on only what changes from here is new.
    pub fn mark_drawn(&mut self) {
        self.redraw.drawn(Some(FIELD));
    }

    /// Stop now (the player left): the rounds so far count.
    pub fn finish(&mut self, now_ms: u64) {
        if !self.is_over() {
            self.phase = Phase::Over { since_ms: now_ms };
        }
    }

    fn set_lit(&mut self, lit: Option<u8>) {
        if self.lit != lit {
            self.lit = lit;
            self.redraw.touch();
        }
    }

    fn enter(&mut self, stage: Stage) {
        self.stage = stage;
        self.redraw.touch();
    }

    fn show(&mut self, index: usize, tick: &mut Tick) {
        self.enter(Stage::Show { index });
        self.set_lit(Some(self.row[index]));
        tick.sound = Some("tap");
    }

    fn fail(&mut self, wrong: Option<u8>, tick: &mut Tick) {
        let right = self.expected().unwrap_or(0);
        self.t = 0;
        self.echo_ms = 0;
        self.enter(Stage::Failed { wrong, right });
        self.set_lit(None);
        tick.sound = Some("sad");
    }

    /// A tap at (x, y): the sound of a right rune or of the mistake, or `None` when the tap is not
    /// on a rune or it is not the player's turn.
    pub fn tap(&mut self, x: i32, y: i32) -> Option<&'static str> {
        let Stage::Input { pos } = self.stage else { return None };
        if self.is_over() {
            return None;
        }
        let k = tile_at(x, y)?;
        self.idle_ms = 0;
        if k != self.row[pos] {
            let mut tick = Tick::default();
            self.fail(Some(k), &mut tick);
            return tick.sound;
        }
        self.set_lit(Some(k));
        self.echo_ms = ECHO_MS;
        if pos + 1 < self.round {
            self.enter(Stage::Input { pos: pos + 1 });
            return Some("tap");
        }
        self.completed += 1;
        self.redraw.hud();
        self.t = 0;
        self.enter(Stage::Pause);
        Some("play")
    }

    /// Play on up to the host's time `now_ms`.
    pub fn step(&mut self, now_ms: u64) -> Tick {
        let mut tick = Tick::default();
        if self.is_over() {
            return tick;
        }
        let dt = self.clock.advance(now_ms);
        self.t += dt;
        if matches!(self.stage, Stage::Input { .. }) {
            self.idle_ms += dt;
        }
        if self.echo_ms > 0 {
            self.echo_ms = self.echo_ms.saturating_sub(dt);
            if self.echo_ms == 0 {
                self.set_lit(None);
            }
        }
        loop {
            match self.stage {
                Stage::Intro if self.t >= INTRO_MS => {
                    self.t -= INTRO_MS;
                    self.show(0, &mut tick);
                }
                Stage::Show { index } => {
                    if self.t >= LIT_MS + GAP_MS {
                        self.t -= LIT_MS + GAP_MS;
                        if index + 1 < self.round {
                            self.show(index + 1, &mut tick);
                        } else {
                            self.idle_ms = 0;
                            self.enter(Stage::Input { pos: 0 });
                            self.set_lit(None);
                        }
                    } else {
                        if self.t >= LIT_MS {
                            self.set_lit(None);
                        }
                        break;
                    }
                }
                Stage::Input { .. } => {
                    if self.idle_ms >= IDLE_MS {
                        self.fail(None, &mut tick);
                    }
                    break;
                }
                Stage::Pause if self.t >= PAUSE_MS => {
                    if self.round >= ROUNDS {
                        self.phase = Phase::Over { since_ms: now_ms };
                        tick.finished = true;
                        break;
                    }
                    self.t -= PAUSE_MS;
                    self.round += 1;
                    self.show(0, &mut tick);
                }
                Stage::Failed { .. } if self.t >= FAIL_MS => {
                    self.phase = Phase::Over { since_ms: now_ms };
                    tick.finished = true;
                    break;
                }
                _ => break,
            }
        }
        tick
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rolls the numbers it is given, one after the other.
    struct Script(Vec<u32>, usize);
    impl Rng for Script {
        fn below(&mut self, n: u32) -> u32 {
            let v = self.0[self.1 % self.0.len()] % n;
            self.1 += 1;
            v
        }
    }

    /// The row 0 1 2 3 0 1 2 3 0.
    fn game() -> Rig {
        Rig { g: RuneGame::new(0, &mut Script(vec![0, 1, 2, 3], 0)), t: 0, finished: 0, sounds: Vec::new() }
    }

    struct Rig {
        g: RuneGame,
        t: u64,
        finished: u32,
        sounds: Vec<&'static str>,
    }

    impl Rig {
        /// Play on to the host time `to`, in steps of 50 ms like the host does.
        fn to(&mut self, to: u64) {
            while self.t < to {
                self.t = (self.t + 50).min(to);
                let tick = self.g.step(self.t);
                self.finished += u32::from(tick.finished);
                self.sounds.extend(tick.sound);
            }
        }

        fn wait_for_input(&mut self) {
            let limit = self.t + 20_000;
            while !matches!(self.g.stage(), Stage::Input { .. }) {
                self.to(self.t + 50);
                assert!(self.t < limit && !self.g.is_over(), "no turn for the player, stage {:?}", self.g.stage());
            }
        }

        fn tap_tile(&mut self, k: u8) -> Option<&'static str> {
            let r = tile(usize::from(k));
            let sound = self.g.tap(r.x + r.w / 2, r.y + r.h / 2);
            self.sounds.extend(sound);
            sound
        }

        /// Repeat the whole row of the round right.
        fn play_round(&mut self) {
            self.wait_for_input();
            while let Some(k) = self.g.expected() {
                self.tap_tile(k);
                self.to(self.t + 100);
            }
        }
    }

    #[test]
    fn the_row_is_rolled_when_the_game_starts() {
        let r = game();
        assert_eq!(r.g.row, [0, 1, 2, 3, 0, 1, 2, 3, 0]);
        assert_eq!((r.g.round(), r.g.score(), r.g.stage()), (1, 0, Stage::Intro));
    }

    #[test]
    fn the_first_round_shows_one_rune_then_it_is_the_players_turn() {
        let mut r = game();
        r.to(u64::from(INTRO_MS) - 50);
        assert_eq!(r.g.lit(), None);
        r.to(u64::from(INTRO_MS));
        assert_eq!((r.g.lit(), r.g.stage()), (Some(0), Stage::Show { index: 0 }));
        assert_eq!(r.sounds, ["tap"], "the rune sounds as it lights");
        r.to(u64::from(INTRO_MS + LIT_MS));
        assert_eq!(r.g.lit(), None, "dark in the gap");
        r.to(u64::from(INTRO_MS + LIT_MS + GAP_MS));
        assert_eq!((r.g.lit(), r.g.stage(), r.g.expected()), (None, Stage::Input { pos: 0 }, Some(0)));
    }

    #[test]
    fn a_later_round_shows_the_whole_row_in_order() {
        let mut r = game();
        r.play_round();
        r.sounds.clear();
        let mut seen = Vec::new();
        let mut was_lit = r.g.lit();
        while !matches!(r.g.stage(), Stage::Input { .. }) {
            r.to(r.t + 50);
            if let Some(k) = r.g.lit().filter(|_| r.g.lit() != was_lit) {
                seen.push(k);
            }
            was_lit = r.g.lit();
            assert!(r.t < 10_000);
        }
        assert_eq!(r.g.round(), 2);
        assert_eq!(seen, [0, 1], "round two shows the first two runes");
    }

    #[test]
    fn taps_are_ignored_while_the_row_is_shown() {
        let mut r = game();
        r.to(u64::from(INTRO_MS) + 100);
        assert_eq!(r.tap_tile(0), None);
        assert_eq!(r.tap_tile(3), None);
        assert_eq!(r.g.stage(), Stage::Show { index: 0 });
        assert_eq!(r.g.score(), 0);
    }

    #[test]
    fn a_tap_beside_the_tiles_does_nothing_and_the_tiles_are_found_by_place() {
        let mut r = game();
        r.wait_for_input();
        assert_eq!(r.g.tap(CENTER_X, tile(0).y - 15), None, "over the tiles");
        assert_eq!(r.g.tap(5, 5), None);
        assert_eq!(r.g.stage(), Stage::Input { pos: 0 });
        for i in 0..4 {
            let t = tile(i);
            assert_eq!(tile_at(t.x + t.w / 2, t.y + t.h / 2), Some(i as u8));
            assert_eq!(tile_at(t.x + 1, t.y + 1), Some(i as u8));
        }
    }

    #[test]
    fn repeating_the_row_completes_the_round_and_the_next_one_is_one_rune_longer() {
        let mut r = game();
        r.play_round();
        assert_eq!(r.g.score(), 1);
        assert_eq!(r.g.stage(), Stage::Pause);
        assert!(r.sounds.contains(&"play"), "{:?}", r.sounds);
        r.play_round();
        assert_eq!((r.g.score(), r.g.round()), (2, 2));
        r.wait_for_input();
        r.play_round();
        assert_eq!((r.g.score(), r.g.round()), (3, 3));
        // the rune that was tapped lights for a moment
        r.wait_for_input();
        r.tap_tile(0);
        assert_eq!(r.g.lit(), Some(0));
        r.to(r.t + u64::from(ECHO_MS));
        assert_eq!(r.g.lit(), None);
    }

    #[test]
    fn a_wrong_rune_ends_the_game_with_the_rounds_so_far_after_showing_the_right_one() {
        let mut r = game();
        r.play_round();
        r.play_round();
        r.wait_for_input();
        assert_eq!(r.g.expected(), Some(0));
        assert_eq!(r.tap_tile(1), Some("sad"));
        assert_eq!(r.g.stage(), Stage::Failed { wrong: Some(1), right: 0 });
        assert!(!r.g.is_over(), "the right rune shows first");
        assert_eq!(r.tap_tile(0), None, "no more taps");
        r.to(r.t + u64::from(FAIL_MS));
        assert!(r.g.is_over());
        assert_eq!(r.g.score(), 2);
        assert_eq!(r.finished, 1);
        r.to(r.t + 5000);
        assert_eq!(r.finished, 1, "reported once only");
    }

    #[test]
    fn a_mistake_in_the_middle_of_a_row_ends_it_too() {
        let mut r = game();
        r.play_round();
        r.wait_for_input();
        assert_eq!(r.tap_tile(0), Some("tap"));
        assert_eq!(r.tap_tile(0), Some("sad"), "the second rune is 1");
        assert_eq!(r.g.stage(), Stage::Failed { wrong: Some(0), right: 1 });
    }

    #[test]
    fn nine_rounds_are_the_most_and_end_the_game_with_nine() {
        let mut r = game();
        for round in 1..=ROUNDS {
            r.play_round();
            assert_eq!(r.g.score() as usize, round);
            assert_eq!(r.g.round(), round);
        }
        assert!(!r.g.is_over());
        r.to(r.t + u64::from(PAUSE_MS));
        assert!(r.g.is_over());
        assert_eq!((r.g.score(), r.finished), (9, 1));
    }

    #[test]
    fn waiting_too_long_counts_as_a_mistake() {
        let mut r = game();
        r.play_round();
        r.wait_for_input();
        r.to(r.t + u64::from(IDLE_MS) - 100);
        assert!(matches!(r.g.stage(), Stage::Input { .. }));
        r.to(r.t + 100);
        assert!(matches!(r.g.stage(), Stage::Failed { wrong: None, .. }));
        r.to(r.t + u64::from(FAIL_MS));
        assert!(r.g.is_over() && r.g.score() == 1);
    }

    #[test]
    fn every_tap_gives_the_player_more_time() {
        let mut r = game();
        r.play_round();
        r.wait_for_input();
        r.to(r.t + u64::from(IDLE_MS) - 500);
        r.tap_tile(0);
        r.to(r.t + u64::from(IDLE_MS) - 500);
        assert!(matches!(r.g.stage(), Stage::Input { pos: 1 }));
    }

    #[test]
    fn leaving_early_keeps_the_rounds_and_a_pause_is_not_played_through() {
        let mut r = game();
        r.play_round();
        r.g.finish(r.t);
        assert!(r.g.is_over() && r.g.score() == 1);
        assert!(!r.g.step(r.t + 10_000).finished);
        let mut r = game();
        r.to(100);
        r.g.step(100 + 3_600_000);
        assert_eq!(r.g.stage(), Stage::Intro, "an hour of light sleep is a moment");
    }

    #[test]
    fn the_same_inputs_give_the_same_game_however_often_step_is_called() {
        let run = |stride: u64| {
            let mut r = game();
            while r.t < 3000 {
                r.to(r.t + stride);
            }
            (r.g.stage(), r.g.lit())
        };
        assert_eq!(run(50), run(100));
        assert_eq!(run(50), run(250));
    }

    #[test]
    fn the_redraw_area_is_the_field_when_something_lit_up_and_the_display_when_a_round_is_done() {
        let mut r = game();
        r.g.mark_drawn();
        assert_eq!(r.g.dirty_area(), None, "nothing changed");
        r.to(u64::from(INTRO_MS));
        assert_eq!(r.g.dirty_area(), Some(FIELD));
        r.g.mark_drawn();
        r.to(r.t + 100);
        assert_eq!(r.g.dirty_area(), None, "a rune that stays lit is no change");
        r.play_round();
        assert!(r.g.dirty_area().is_some_and(|d| d.y <= HUD.y && d.y + d.h >= FIELD.y + FIELD.h), "the display of the rounds and the field");
    }

    #[test]
    fn the_tiles_and_the_hint_stay_inside_the_field_and_the_round_panel() {
        let inside = |a: Rect, b: Rect| a.x >= b.x && a.y >= b.y && a.x + a.w <= b.x + b.w && a.y + a.h <= b.y + b.h;
        let on_panel = |x: i32, y: i32| (x - 233) * (x - 233) + (y - 233) * (y - 233) <= 233 * 233;
        for r in (0..4).map(tile).chain([HINT, FIELD]) {
            for (x, y) in [(r.x, r.y), (r.x + r.w - 1, r.y), (r.x, r.y + r.h - 1), (r.x + r.w - 1, r.y + r.h - 1)] {
                assert!(on_panel(x, y), "{r:?} sticks out at ({x}, {y})");
            }
        }
        for r in (0..4).map(tile).chain([HINT]) {
            assert!(inside(r, FIELD), "{r:?}");
        }
        for i in 0..3 {
            for j in i + 1..4 {
                let (a, b) = (tile(i).inflate(6), tile(j).inflate(6));
                assert!(!a.contains(b.x, b.y) && !b.contains(a.x, a.y), "the touch zones of {i} and {j} overlap");
            }
        }
        const { assert!(HINT.y >= HUD.y + HUD.h - 6) }; // the hint sits under the display
    }
}
