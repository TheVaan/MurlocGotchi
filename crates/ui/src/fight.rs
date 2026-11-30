//! The fight as the screens see it: a [`FightView`] holds the battle of `murlocgotchi_core`, which
//! step the screen is at (choosing, showing what the last round did, the result) and the reward.
//! Pure logic, no pixels: the picture is drawn from this state (see `render/battle.rs`).
//!
//! A round: the player taps attack, defend or flee ([`FightView::choose`]); the battle plays the
//! round at once and the screen shows what happened for [`SHOW_MS`] (the blows, the damage). Then
//! it is either the next choice or, when somebody is down, the result with the reward the game
//! gives ([`FightView::step`]).
use murlocgotchi_core::{Battle, BattleAction, BattleOutcome, Enemy, FightReward, Game, Rng, Side, Strike, TurnReport};

/// How long the blows of a round are shown.
pub const SHOW_MS: u64 = 1300;
/// A tap on the result right after it came up is an accident (the tap that struck the last blow).
pub const RESULT_GUARD_MS: u64 = 800;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Waiting for the player's choice.
    Choose,
    /// The blows of the last round show; `since_ms` is when they began.
    Showing { since_ms: u64 },
    /// The fight is over: the result shows.
    Result { since_ms: u64 },
}

pub struct FightView {
    battle: Battle,
    phase: Phase,
    last: Option<TurnReport>,
    reward: Option<FightReward>,
}

impl FightView {
    /// Start a fight for the game, if it may fight now (see `Game::can_fight`): an enemy near its
    /// level is picked.
    pub fn start<R: Rng + ?Sized>(game: &Game, rng: &mut R) -> Option<Self> {
        game.can_fight().ok()?;
        let enemy = Enemy::pick(game, rng);
        Some(Self { battle: Battle::new(game, enemy), phase: Phase::Choose, last: None, reward: None })
    }

    pub fn battle(&self) -> &Battle {
        &self.battle
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// What the last round did, while it shows (and on the result).
    pub fn last(&self) -> Option<&TurnReport> {
        self.last.as_ref()
    }

    /// What the game gave for the end of the fight, once the result is up.
    pub fn reward(&self) -> Option<FightReward> {
        self.reward
    }

    pub fn outcome(&self) -> Option<BattleOutcome> {
        self.battle.outcome()
    }

    /// The player's choice for the next round; ignored unless the screen waits for it. Fleeing
    /// ends the fight at once (nothing is shown, the host leaves).
    pub fn choose<R: Rng + ?Sized>(&mut self, action: BattleAction, now_ms: u64, rng: &mut R) {
        if self.phase != Phase::Choose {
            return;
        }
        let report = self.battle.turn(action, rng);
        self.last = Some(report);
        self.phase = Phase::Showing { since_ms: now_ms };
    }

    /// Move on to `now_ms`: when the blows have been shown, the next choice comes, or the result
    /// of a fight that is over (the game's reward is taken then, once). Returns true when the
    /// result has just come up.
    pub fn step<R: Rng + ?Sized>(&mut self, game: &mut Game, now_ms: u64, rng: &mut R) -> bool {
        let Phase::Showing { since_ms } = self.phase else { return false };
        // fleeing has nothing to show
        let fled = self.battle.outcome() == Some(BattleOutcome::Fled);
        if !fled && now_ms.saturating_sub(since_ms) < SHOW_MS {
            return false;
        }
        match self.battle.outcome() {
            None => {
                self.phase = Phase::Choose;
                false
            }
            Some(outcome) => {
                let enemy = *self.battle.enemy();
                self.reward = game.finish_fight_against(&enemy, outcome, rng).ok();
                self.phase = Phase::Result { since_ms: now_ms };
                true
            }
        }
    }

    /// The strikes of the round that shows, in order (one or two).
    fn strikes(&self) -> impl Iterator<Item = Strike> + '_ {
        self.last.iter().flat_map(|r| r.strikes.iter().flatten().copied())
    }

    /// The strike that is being shown at `now_ms` while the round shows: the blows share the time
    /// of the round equally. The number is its place in the round (0 first), the time is how long
    /// that blow has been showing.
    pub fn current_strike(&self, now_ms: u64) -> Option<(usize, Strike, u64)> {
        let Phase::Showing { since_ms } = self.phase else { return None };
        let count = self.strikes().count() as u64;
        if count == 0 {
            return None;
        }
        let elapsed = now_ms.saturating_sub(since_ms);
        let each = SHOW_MS / count;
        let index = (elapsed / each).min(count - 1);
        let strike = self.strikes().nth(index as usize)?;
        Some((index as usize, strike, elapsed - index * each))
    }

    /// The hit points the bars show at `now_ms`: the battle already played the whole round, so the
    /// blows that have not landed yet are added back until they do (player, enemy).
    pub fn shown_hp(&self, now_ms: u64) -> (u16, u16) {
        let (mut player, mut enemy) = (self.battle.player_hp(), self.battle.enemy_hp());
        if let Some((index, _, _)) = self.current_strike(now_ms) {
            for strike in self.strikes().skip(index + 1) {
                match strike.attacker {
                    Side::Player => enemy = enemy.saturating_add(strike.damage),
                    Side::Enemy => player = player.saturating_add(strike.damage),
                }
            }
        }
        (player.min(self.battle.player_max_hp()), enemy.min(self.battle.enemy_max_hp()))
    }

    /// The result may be left by a tap (not in the first moments).
    pub fn may_leave(&self, now_ms: u64) -> bool {
        match self.phase {
            Phase::Result { since_ms } => now_ms.saturating_sub(since_ms) >= RESULT_GUARD_MS,
            _ => false,
        }
    }

    /// Whether the fight was fled: the host goes back to the creature without a result screen.
    pub fn fled(&self) -> bool {
        self.battle.outcome() == Some(BattleOutcome::Fled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use murlocgotchi_core::{Area, Needs, Stage, XorShift32};

    fn game() -> Game {
        let mut g = Game::new(0, Area::ALL[0]);
        g.stage = Stage::Baby;
        g.potential = [20; 5];
        g.needs = Needs { food: 90, joy: 90, energy: 90, hygiene: 90 };
        g
    }

    #[test]
    fn a_fight_starts_only_for_a_murloc_that_may_fight() {
        let mut rng = XorShift32::new(3);
        assert!(FightView::start(&game(), &mut rng).is_some());
        let mut tired = game();
        tired.needs.energy = 10;
        assert!(FightView::start(&tired, &mut rng).is_none());
        let mut asleep = game();
        asleep.sleeping = true;
        assert!(FightView::start(&asleep, &mut rng).is_none());
        assert!(FightView::start(&Game::new(0, Area::ALL[0]), &mut rng).is_none(), "an egg");
    }

    #[test]
    fn a_round_shows_for_a_while_and_then_the_next_choice_comes() {
        let mut g = game();
        let mut rng = XorShift32::new(5);
        let mut v = FightView::start(&g, &mut rng).unwrap();
        assert_eq!(v.phase(), Phase::Choose);
        v.choose(BattleAction::Defend, 1000, &mut rng);
        assert_eq!(v.phase(), Phase::Showing { since_ms: 1000 });
        assert!(v.last().is_some());
        // a second choice while the round shows is ignored
        let turns = v.battle().turns();
        v.choose(BattleAction::Attack, 1100, &mut rng);
        assert_eq!(v.battle().turns(), turns);
        assert!(!v.step(&mut g, 1000 + SHOW_MS - 1, &mut rng));
        assert_eq!(v.phase(), Phase::Showing { since_ms: 1000 });
        if !v.battle().is_over() {
            v.step(&mut g, 1000 + SHOW_MS, &mut rng);
            assert_eq!(v.phase(), Phase::Choose);
        }
    }

    #[test]
    fn a_fight_runs_to_its_end_and_the_reward_is_taken_once() {
        let mut g = game();
        let mut rng = XorShift32::new(11);
        let mut v = FightView::start(&g, &mut rng).unwrap();
        let (xp_before, energy_before) = (g.xp, g.needs.energy);
        let mut now = 0;
        let mut results = 0;
        for _ in 0..40 {
            v.choose(BattleAction::Attack, now, &mut rng);
            now += SHOW_MS;
            if v.step(&mut g, now, &mut rng) {
                results += 1;
            }
            if matches!(v.phase(), Phase::Result { .. }) {
                break;
            }
        }
        assert_eq!(results, 1);
        let reward = v.reward().expect("the result has a reward");
        assert!(reward.xp > 0 && g.xp == xp_before + reward.xp, "experience is given");
        assert!(g.needs.energy < energy_before, "a fight costs energy");
        // more steps change nothing
        let (xp, energy) = (g.xp, g.needs.energy);
        v.step(&mut g, now + 5000, &mut rng);
        assert_eq!((g.xp, g.needs.energy), (xp, energy));
        // a tap leaves only after the guard time
        assert!(!v.may_leave(now + RESULT_GUARD_MS - 1) && v.may_leave(now + RESULT_GUARD_MS));
    }

    #[test]
    fn fleeing_ends_at_once_without_a_reward_or_a_cost() {
        let mut g = game();
        let mut rng = XorShift32::new(2);
        let mut v = FightView::start(&g, &mut rng).unwrap();
        let before = (g.xp, g.needs);
        v.choose(BattleAction::Flee, 500, &mut rng);
        assert!(v.fled());
        assert!(v.step(&mut g, 500, &mut rng), "nothing to show: the result is there at once");
        assert_eq!((g.xp, g.needs), before);
    }
}
