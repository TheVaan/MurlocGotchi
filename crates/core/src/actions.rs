//! What the player can do: feed, play, clean, caress, send to bed or wake, tap the egg.
//!
//! Numbers: `docs/planung/05-spielwerte-phase-1.md`. An action that does not apply (the murloc is an
//! egg or asleep, it is full) returns an [`ActionError`] and changes nothing.
use crate::game::{Game, SleepOrigin, Stage};
use crate::rng::Rng;
use crate::values::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionError {
    /// Still an egg (only tapping the egg works).
    IsEgg,
    /// Not an egg any more (tapping the egg).
    NotEgg,
    /// Asleep (wake it first).
    Asleep,
    /// Food is already at 100: feeding more would only overfeed.
    Full,
    /// A food kind outside `0..FOOD_KINDS`.
    UnknownFood,
}

/// What the screen and the speaker should show after an action.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Outcome {
    /// Show the heart.
    pub heart: bool,
    /// The favourite food was just found out.
    pub favorite_found: bool,
    /// Tapping the egg made it hatch.
    pub hatched: bool,
}

fn gain(v: u8, add: u8) -> u8 {
    v.saturating_add(add).min(100)
}

impl Game {
    fn require_awake_baby(&self) -> Result<(), ActionError> {
        if self.is_egg() {
            Err(ActionError::IsEgg)
        } else if self.sleeping {
            Err(ActionError::Asleep)
        } else {
            Ok(())
        }
    }

    /// Bond from an action; at most [`BOND_DAILY_CAP`] points per day.
    fn add_bond(&mut self, amount: u8) {
        if self.bond_today >= BOND_DAILY_CAP {
            return;
        }
        self.bond = gain(self.bond, amount);
        self.bond_today = self.bond_today.saturating_add(amount);
    }

    /// The first care of a new day moves the streak on and adds bond (TP `registerCare`). The
    /// day is the UTC day of the last time reference; with no clock nothing is counted.
    fn register_care(&mut self) {
        if self.is_egg() {
            return;
        }
        let day = (self.last_unix / 86_400) as u32;
        if day == 0 || day == self.last_care_day {
            return;
        }
        if self.last_care_day == 0 || day == self.last_care_day + 1 {
            self.streak = self.streak.saturating_add(1);
        } else {
            self.streak = 1;
        }
        self.last_care_day = day;
        self.bond_today = 0;
        self.best_streak = self.best_streak.max(self.streak);
        self.bond = gain(self.bond, BOND_DAILY_BONUS);
    }

    /// Feed one of the three foods (`0..FOOD_KINDS`). The favourite gives more food, joy and bond
    /// and is found out.
    pub fn feed(&mut self, food_kind: u8) -> Result<Outcome, ActionError> {
        if food_kind >= FOOD_KINDS {
            return Err(ActionError::UnknownFood);
        }
        self.require_awake_baby()?;
        if self.needs.food >= 100 {
            return Err(ActionError::Full);
        }
        let mut out = Outcome::default();
        if food_kind == self.favorite_food {
            self.needs.food = gain(self.needs.food, FAVORITE_FOOD_GAIN);
            self.needs.joy = gain(self.needs.joy, FAVORITE_JOY_GAIN);
            out.heart = true;
            out.favorite_found = !self.favorite_known;
            self.favorite_known = true;
            self.add_bond(FAVORITE_BOND_GAIN);
        } else {
            self.needs.food = gain(self.needs.food, FOOD_GAIN);
        }
        self.register_care();
        Ok(out)
    }

    /// The treat: a little food, joy, and it makes the murloc heavier.
    pub fn feed_candy(&mut self) -> Result<Outcome, ActionError> {
        self.require_awake_baby()?;
        if self.needs.food >= 100 {
            return Err(ActionError::Full);
        }
        self.needs.food = gain(self.needs.food, CANDY_FOOD_GAIN);
        self.needs.joy = gain(self.needs.joy, CANDY_JOY_GAIN);
        self.weight = gain(self.weight, CANDY_WEIGHT_GAIN);
        self.register_care();
        Ok(Outcome::default())
    }

    /// Whether the mini game may be started now (not in the egg, not asleep): the same check
    /// [`play_result`](Self::play_result) makes, so the game is not entered only to be refused at the end.
    pub fn can_play(&self) -> Result<(), ActionError> {
        self.require_awake_baby()
    }

    /// Play without the mini game (a fixed gain); the screens use the mini game instead.
    pub fn play(&mut self) -> Result<Outcome, ActionError> {
        self.require_awake_baby()?;
        self.needs.joy = gain(self.needs.joy, PLAY_JOY_GAIN);
        self.needs.energy = self.needs.energy.saturating_sub(PLAY_ENERGY_COST);
        self.needs.food = self.needs.food.saturating_sub(PLAY_FOOD_COST);
        self.add_bond(PLAY_BOND_GAIN);
        self.register_care();
        Ok(Outcome { heart: true, ..Outcome::default() })
    }

    /// The result of the mini game: `score` = fish caught. Leaving early keeps what was earned,
    /// so any score (also 0) is applied. Trains nothing.
    pub fn play_result(&mut self, score: u32) -> Result<Outcome, ActionError> {
        self.require_awake_baby()?;
        let score = score.min(1000);
        let joy = PLAY_GAME_JOY_BASE as u32 + (2 * score).min(PLAY_GAME_JOY_MAX);
        self.needs.joy = gain(self.needs.joy, joy as u8);
        let energy_cost = (PLAY_GAME_ENERGY_BASE + score / 2).min(100) as u8;
        self.needs.energy = lower_to(self.needs.energy, energy_cost, PLAY_GAME_FLOOR);
        self.needs.food = lower_to(self.needs.food, PLAY_GAME_FOOD_COST, PLAY_GAME_FLOOR);
        let burn = (score * PLAY_GAME_WEIGHT_BURN).min(100) as u8;
        self.weight = self.weight.saturating_sub(burn);
        self.add_bond(PLAY_BOND_GAIN);
        self.register_care();
        Ok(Outcome { heart: score >= PLAY_GAME_HEART_SCORE, ..Outcome::default() })
    }

    /// Bath: clears the poops, hygiene to 100. Works asleep too (as in TamaPoke), not in the egg.
    pub fn clean(&mut self) -> Result<Outcome, ActionError> {
        if self.is_egg() {
            return Err(ActionError::IsEgg);
        }
        self.poops = 0;
        self.needs.hygiene = 100;
        self.add_bond(CLEAN_BOND_GAIN);
        self.register_care();
        Ok(Outcome::default())
    }

    /// Stroke it (a tap on the murloc).
    pub fn caress(&mut self) -> Result<Outcome, ActionError> {
        self.require_awake_baby()?;
        self.needs.joy = gain(self.needs.joy, CARESS_JOY_GAIN);
        self.add_bond(CARESS_BOND_GAIN);
        self.register_care();
        Ok(Outcome { heart: true, ..Outcome::default() })
    }

    /// The light button: asleep becomes awake and the other way round. The choice of the player
    /// beats the night rule until morning.
    pub fn toggle_light(&mut self) -> Result<Outcome, ActionError> {
        if self.is_egg() {
            return Err(ActionError::IsEgg);
        }
        self.sleeping = !self.sleeping;
        self.sleep_origin = SleepOrigin::Player;
        Ok(Outcome::default())
    }

    /// Tap the egg; the third tap hatches it (skin and favourite food are rolled then).
    pub fn tap_egg<R: Rng + ?Sized>(&mut self, rng: &mut R) -> Result<Outcome, ActionError> {
        if self.stage != Stage::Egg {
            return Err(ActionError::NotEgg);
        }
        self.egg_taps += 1;
        let mut out = Outcome::default();
        if self.egg_taps >= EGG_TAPS_TO_HATCH {
            self.hatch(rng);
            out.hatched = true;
        }
        Ok(out)
    }
}

/// Lower `v` by `d` but not below `floor`; a value already at or below the floor stays.
fn lower_to(v: u8, d: u8, floor: u8) -> u8 {
    if v <= floor {
        v
    } else {
        v.saturating_sub(d).max(floor)
    }
}

#[cfg(test)]
mod tests;
