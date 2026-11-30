//! The turn-based fight against an [`Enemy`] (`docs/planung/10-spielwerte-phase-2.md`, section 6).
//!
//! The screen drives it turn by turn: make a [`Battle`] with [`Battle::new`], call
//! [`Battle::turn`] with what the player chose and show the [`TurnReport`]. Everything is
//! decided by the numbers of the two sides and the dice passed in, so a fight can be replayed.
//! The state of a fight is not saved; a fight that is interrupted is simply gone.
//!
//! Rules (TP `battle.cpp`, without types and without dodging or mana; the numbers and the
//! reasons are in `docs/planung/11-kampf-balance.md`):
//! - the faster side strikes first, on equal agility a coin flip (`battleMovesFirst`), each turn;
//! - damage `(2 * level / 5 + 2) * 60 * attack / defense / 50 + 2`, a critical hit (1 in 16)
//!   doubles it, then a spread of 217 to 255 over 255, at least 1; the attack is the strength of
//!   the striker and the defense the stamina of the one struck;
//! - **Defend** is the guard: the enemy strikes first into it with half damage (at least 1) and
//!   the murloc, if it still stands, strikes back with 60 percent of a normal blow (a counter).
//!   After a counter the guard waits two turns; a Defend while it waits only halves the blow and
//!   gives up the murloc's own strike. So the rhythm guard, attack, attack pays (about ten points
//!   of win rate) and spamming the choice does not;
//! - **Flee** ends the fight at once, with no strike and no reward (the cost of a fight is paid
//!   by [`Game::finish_fight`](crate::Game::finish_fight), and fleeing has none);
//! - the enemy always strikes; a fight ends when one side has no hit points left.
use crate::attributes::Attribute;
use crate::enemies::Enemy;
use crate::game::Game;
use crate::rng::Rng;
use crate::values::*;

/// What the player chooses each turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BattleAction {
    Attack,
    Defend,
    Flee,
}

/// A side of the fight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Player,
    Enemy,
}

/// How a fight ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BattleOutcome {
    /// The enemy has no hit points left.
    Victory,
    /// The player has no hit points left.
    Defeat,
    /// The player ran away.
    Fled,
}

/// One strike: who hit, for how much.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Strike {
    pub attacker: Side,
    /// The hit points taken off the other side (already halved if it defended).
    pub damage: u16,
    pub critical: bool,
    /// The player defended, so the damage was halved (only strikes of the enemy).
    pub defended: bool,
    /// The blow is the counter of a guard (only strikes of the player).
    pub counter: bool,
}

/// What happened in one turn, in the order it happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TurnReport {
    pub action: BattleAction,
    /// Up to two strikes, the first one first; none when the player fled or the fight was over.
    pub strikes: [Option<Strike>; 2],
    pub player_hp: u16,
    pub enemy_hp: u16,
    /// `Some` once the fight is over.
    pub outcome: Option<BattleOutcome>,
}

impl TurnReport {
    pub fn is_over(&self) -> bool {
        self.outcome.is_some()
    }

    /// The strike of `side` in this turn, if it happened.
    pub fn strike_of(&self, side: Side) -> Option<Strike> {
        self.strikes.iter().flatten().find(|s| s.attacker == side).copied()
    }
}

/// A fight in progress.
#[derive(Debug, Clone)]
pub struct Battle {
    enemy: Enemy,
    player_level: u8,
    player_strength: u16,
    player_agility: u16,
    player_stamina: u16,
    player_hp: u16,
    enemy_hp: u16,
    turns: u16,
    /// Turns left until a guard strikes back again (0 = ready).
    guard_wait: u8,
    /// The strength of a counter and the wait after one (the constants; the balancing tests try others).
    counter_percent: u32,
    guard_turns: u8,
    outcome: Option<BattleOutcome>,
}

/// The damage of one strike; `defended` halves it afterwards (at least 1 stays).
pub fn damage<R: Rng + ?Sized>(level: u8, attack: u16, defense: u16, defended: bool, rng: &mut R) -> (u16, bool) {
    let base = (2 * u32::from(level) / 5 + 2) * BATTLE_MOVE_POWER * u32::from(attack) / u32::from(defense).max(1) / 50 + 2;
    let critical = rng.below(CRIT_ONE_IN) == 0;
    let base = if critical { base * 2 } else { base };
    let spread = SPREAD_MIN + rng.below(SPREAD_SPAN);
    let mut dmg = (base * spread / SPREAD_DIVISOR).max(1);
    if defended {
        dmg = (dmg / 2).max(1);
    }
    (dmg.min(u32::from(u16::MAX)) as u16, critical)
}

impl Battle {
    /// Start a fight of the murloc as it is now (level, strength, agility and stamina are taken
    /// from `game` at this moment) against `enemy`. Both start with full hit points.
    pub fn new(game: &Game, enemy: Enemy) -> Self {
        let player_stamina = game.attribute_value(Attribute::Stamina);
        Self {
            enemy,
            player_level: game.level(),
            player_strength: game.attribute_value(Attribute::Strength),
            player_agility: game.attribute_value(Attribute::Agility),
            player_stamina,
            player_hp: player_stamina,
            enemy_hp: enemy.max_hp(),
            turns: 0,
            guard_wait: 0,
            counter_percent: GUARD_COUNTER_PERCENT,
            guard_turns: GUARD_WAIT_TURNS,
            outcome: None,
        }
    }

    /// For the balancing tests: another guard.
    #[cfg(test)]
    pub(crate) fn with_guard(mut self, counter_percent: u32, wait_turns: u8) -> Self {
        self.counter_percent = counter_percent;
        self.guard_turns = wait_turns;
        self
    }

    pub fn enemy(&self) -> &Enemy {
        &self.enemy
    }

    /// The name of the enemy for the screen (the player has none in the game).
    pub fn enemy_name(&self) -> &'static str {
        self.enemy.name()
    }

    pub fn player_hp(&self) -> u16 {
        self.player_hp
    }

    pub fn player_max_hp(&self) -> u16 {
        self.player_stamina
    }

    pub fn enemy_hp(&self) -> u16 {
        self.enemy_hp
    }

    pub fn enemy_max_hp(&self) -> u16 {
        self.enemy.max_hp()
    }

    /// Turns played so far.
    pub fn turns(&self) -> u16 {
        self.turns
    }

    pub fn outcome(&self) -> Option<BattleOutcome> {
        self.outcome
    }

    pub fn is_over(&self) -> bool {
        self.outcome.is_some()
    }

    /// Whether the player's side strikes first this turn: more agility, a coin flip on equal.
    fn player_moves_first<R: Rng + ?Sized>(&self, rng: &mut R) -> bool {
        let enemy_agility = self.enemy.attribute_value(Attribute::Agility);
        match self.player_agility.cmp(&enemy_agility) {
            core::cmp::Ordering::Greater => true,
            core::cmp::Ordering::Less => false,
            core::cmp::Ordering::Equal => rng.below(2) == 0,
        }
    }

    /// A blow of the player; a counter of a guard has only [`GUARD_COUNTER_PERCENT`] of the strength.
    fn strike_by_player<R: Rng + ?Sized>(&mut self, counter: bool, rng: &mut R) -> Strike {
        let defense = self.enemy.attribute_value(Attribute::Stamina);
        let (mut dmg, critical) = damage(self.player_level, self.player_strength, defense, false, rng);
        if counter {
            dmg = (u32::from(dmg) * self.counter_percent / 100).max(1) as u16;
        }
        self.enemy_hp = self.enemy_hp.saturating_sub(dmg);
        Strike { attacker: Side::Player, damage: dmg, critical, defended: false, counter }
    }

    fn strike_by_enemy<R: Rng + ?Sized>(&mut self, defended: bool, rng: &mut R) -> Strike {
        let attack = self.enemy.attribute_value(Attribute::Strength);
        let (dmg, critical) = damage(self.enemy.level, attack, self.player_stamina, defended, rng);
        self.player_hp = self.player_hp.saturating_sub(dmg);
        Strike { attacker: Side::Enemy, damage: dmg, critical, defended, counter: false }
    }

    fn settle(&mut self) {
        if self.enemy_hp == 0 {
            self.outcome = Some(BattleOutcome::Victory);
        } else if self.player_hp == 0 {
            self.outcome = Some(BattleOutcome::Defeat);
        }
    }

    /// Whether a guard strikes back this turn (see [`GUARD_COUNTER_PERCENT`] and [`GUARD_WAIT_TURNS`]).
    pub fn guard_ready(&self) -> bool {
        self.guard_wait == 0
    }

    /// Play one turn. After the end of the fight this changes nothing and reports the final state.
    pub fn turn<R: Rng + ?Sized>(&mut self, action: BattleAction, rng: &mut R) -> TurnReport {
        let mut strikes = [None, None];
        if self.outcome.is_none() {
            self.turns = self.turns.saturating_add(1);
            match action {
                BattleAction::Flee => self.outcome = Some(BattleOutcome::Fled),
                BattleAction::Attack => {
                    self.guard_wait = self.guard_wait.saturating_sub(1);
                    let order = if self.player_moves_first(rng) { [Side::Player, Side::Enemy] } else { [Side::Enemy, Side::Player] };
                    for (n, side) in order.into_iter().enumerate() {
                        strikes[n] = Some(match side {
                            Side::Player => self.strike_by_player(false, rng),
                            Side::Enemy => self.strike_by_enemy(false, rng),
                        });
                        self.settle();
                        if self.outcome.is_some() {
                            break;
                        }
                    }
                }
                BattleAction::Defend => {
                    // the enemy strikes first into the guard (half damage); a guard that is ready
                    // and still stands strikes back, and then has to wait
                    let ready = self.guard_ready();
                    self.guard_wait = if ready { self.guard_turns } else { self.guard_wait.saturating_sub(1) };
                    strikes[0] = Some(self.strike_by_enemy(true, rng));
                    self.settle();
                    if ready && self.outcome.is_none() {
                        strikes[1] = Some(self.strike_by_player(true, rng));
                        self.settle();
                    }
                }
            }
        }
        TurnReport { action, strikes, player_hp: self.player_hp, enemy_hp: self.enemy_hp, outcome: self.outcome }
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod balance;
#[cfg(test)]
mod economy;
