//! The training games: one place that turns the result of a game into needs, weight, bond,
//! experience and training points (`docs/planung/10-spielwerte-phase-2.md`, section 5).
//!
//! The games themselves (what is tapped, how long) live in the UI crate; they only hand over a
//! score. An egg or a sleeping murloc refuses, like [`Game::can_play`].
use super::{gain, lower_to, ActionError, Outcome};
use crate::attributes::Attribute;
use crate::game::Game;
use crate::values::*;

/// The most training points (and experience) one game can give.
pub const TRAIN_MAX_GAIN: u8 = 18;
/// A gain from this on shows a heart.
pub const TRAIN_HEART_GAIN: u8 = 5;

/// What one game costs and gives besides the training.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Costs {
    /// Energy lost, but never below [`PLAY_GAME_FLOOR`] (a lower value stays as it is).
    pub energy: u8,
    /// Food lost, with the same floor.
    pub food: u8,
    /// Joy gained.
    pub joy: u8,
}

/// The training games (the UI has a game for each).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Training {
    /// The punching bag: strength. The score is the number of hits.
    Bag,
    /// Catch fish: agility. The score is the number of fish.
    Fishing,
    /// Rune memory: intellect. The score is the number of rounds completed.
    Runes,
    /// Meditation: spirit. The score is the number of taps on the beat.
    Meditation,
}

impl Training {
    pub const ALL: [Training; 4] = [Training::Bag, Training::Fishing, Training::Runes, Training::Meditation];

    /// The attribute the game trains.
    pub const fn attribute(self) -> Attribute {
        match self {
            Training::Bag => Attribute::Strength,
            Training::Fishing => Attribute::Agility,
            Training::Runes => Attribute::Intellect,
            Training::Meditation => Attribute::Spirit,
        }
    }

    pub const fn costs(self) -> Costs {
        match self {
            Training::Bag => Costs { energy: 24, food: 5, joy: 6 },
            // the rune game costs the same as the fishing game
            Training::Fishing | Training::Runes => Costs { energy: 25, food: 4, joy: 4 },
            Training::Meditation => Costs { energy: 15, food: 3, joy: 4 },
        }
    }

    /// The training points a score earns: bag `hits / 4`, fish one per fish, runes two per
    /// round, meditation `beats / 2`; at most [`TRAIN_MAX_GAIN`].
    pub fn gain(self, score: u32) -> u8 {
        let g = match self {
            Training::Bag => score / 4,
            Training::Fishing => score,
            Training::Runes => score.saturating_mul(2),
            Training::Meditation => score / 2,
        };
        g.min(u32::from(TRAIN_MAX_GAIN)) as u8
    }

    /// The weight a score burns: the bag `hits / 3`, fishing two per fish, nothing for the
    /// games that are played sitting still.
    pub fn weight_burn(self, score: u32) -> u8 {
        let b = match self {
            Training::Bag => score / 3,
            Training::Fishing => score.saturating_mul(2),
            Training::Runes | Training::Meditation => 0,
        };
        b.min(100) as u8
    }
}

/// What a game gave.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Trained {
    /// The gain the score earned: bond, experience and the points offered to the attribute.
    pub gain: u8,
    /// The training points that really went in (less than `gain` near the cap, 0 at it).
    pub trained: u8,
    /// The experience made the level rise.
    pub leveled_up: bool,
    /// The heart is on for a gain of [`TRAIN_HEART_GAIN`] or more.
    pub outcome: Outcome,
}

impl Game {
    /// The result of a training game with `score` (see [`Training`]): the costs, the weight, bond
    /// `2 + gain / 6` (within the daily cap), experience = gain and the training points. Leaving a
    /// game early gives what was reached, so any score (also 0) is applied.
    pub fn train(&mut self, kind: Training, score: u32) -> Result<Trained, ActionError> {
        self.train_result(kind.attribute(), kind.gain(score), kind.costs(), kind.weight_burn(score))
    }

    /// The same for any attribute, gain, costs and weight; [`train`](Self::train) fills them in.
    /// Needs stay within 0 to 100.
    pub fn train_result(&mut self, attribute: Attribute, earned: u8, costs: Costs, weight_burn: u8) -> Result<Trained, ActionError> {
        self.require_awake_baby()?;
        // a tired murloc cannot give its all: with less energy to spend than the game costs, the
        // result shrinks in the same ratio (and the energy still stops at the floor)
        let spend = self.needs.energy.saturating_sub(PLAY_GAME_FLOOR).min(costs.energy);
        let earned = if costs.energy == 0 { earned } else { (u32::from(earned.min(TRAIN_MAX_GAIN)) * u32::from(spend) / u32::from(costs.energy)) as u8 };
        self.needs.joy = gain(self.needs.joy, costs.joy);
        self.needs.energy -= spend;
        self.needs.food = lower_to(self.needs.food, costs.food, PLAY_GAME_FLOOR);
        self.weight = self.weight.saturating_sub(weight_burn);
        self.add_bond(2 + earned / 6);
        self.register_care();
        let trained = self.add_training(attribute, earned);
        let leveled_up = self.add_xp(u32::from(earned));
        Ok(Trained { gain: earned, trained, leveled_up, outcome: Outcome { heart: earned >= TRAIN_HEART_GAIN, ..Outcome::default() } })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{Area, Catchup, Needs};

    const T0: u64 = 1_800_000_000;

    struct Fixed(u32);
    impl crate::rng::Rng for Fixed {
        fn below(&mut self, n: u32) -> u32 {
            self.0.min(n - 1)
        }
    }

    fn baby() -> Game {
        let mut g = Game::new(T0, Area::ElwynnForest);
        g.advance(T0 + 180, Catchup::Live, &mut Fixed(1));
        g.needs = Needs { food: 80, joy: 40, energy: 80, hygiene: 80 };
        // the first care of the day would add its own bond bonus: leave it out of these numbers
        g.last_care_day = (g.last_unix / 86_400) as u32;
        g
    }

    #[test]
    fn the_gain_follows_the_approved_formulas_and_stops_at_18() {
        assert_eq!([0, 3, 4, 39, 40, 72, 500].map(|h| Training::Bag.gain(h)), [0, 0, 1, 9, 10, 18, 18]);
        assert_eq!([0, 7, 18, 19, 500].map(|f| Training::Fishing.gain(f)), [0, 7, 18, 18, 18]);
        assert_eq!([0, 1, 4, 9, 20].map(|r| Training::Runes.gain(r)), [0, 2, 8, 18, 18], "nine rounds are the most");
        assert_eq!([0, 1, 2, 15, 36, 99].map(|b| Training::Meditation.gain(b)), [0, 0, 1, 7, 18, 18]);
        assert_eq!(Training::Bag.gain(u32::MAX), 18);
        assert_eq!(Training::Runes.gain(u32::MAX), 18, "no overflow");
    }

    #[test]
    fn each_game_trains_its_own_attribute() {
        assert_eq!(Training::ALL.map(Training::attribute), [Attribute::Strength, Attribute::Agility, Attribute::Intellect, Attribute::Spirit]);
    }

    #[test]
    fn the_bag_costs_24_energy_5_food_gives_6_joy_and_burns_a_third_of_the_hits_in_weight() {
        let mut g = baby();
        g.weight = 30;
        let t = g.train(Training::Bag, 12).unwrap();
        assert_eq!(g.needs, Needs { food: 75, joy: 46, energy: 56, hygiene: 80 });
        assert_eq!(g.weight, 26);
        assert_eq!((t.gain, t.trained), (3, 3));
        assert_eq!(g.training[Attribute::Strength.index()], 3);
        assert!(!t.outcome.heart);
    }

    #[test]
    fn fishing_trains_agility_for_25_energy_4_food_and_gives_only_4_joy() {
        let mut g = baby();
        g.weight = 30;
        let t = g.train(Training::Fishing, 5).unwrap();
        assert_eq!(g.needs, Needs { food: 76, joy: 44, energy: 55, hygiene: 80 });
        assert_eq!(g.weight, 20, "two per fish, as before");
        assert_eq!(g.training[Attribute::Agility.index()], 5);
        assert!(t.outcome.heart, "five points show a heart");
    }

    #[test]
    fn runes_cost_like_fishing_burn_no_weight_and_train_intellect() {
        let mut g = baby();
        g.weight = 30;
        g.train(Training::Runes, 4).unwrap();
        assert_eq!(g.needs, Needs { food: 76, joy: 44, energy: 55, hygiene: 80 });
        assert_eq!(g.weight, 30);
        assert_eq!(g.training[Attribute::Intellect.index()], 8);
    }

    #[test]
    fn meditation_costs_15_energy_3_food_and_gives_4_joy() {
        let mut g = baby();
        g.train(Training::Meditation, 14).unwrap();
        assert_eq!(g.needs, Needs { food: 77, joy: 44, energy: 65, hygiene: 80 });
        assert_eq!(g.training[Attribute::Spirit.index()], 7);
    }

    #[test]
    fn energy_and_food_stop_at_5_and_a_lower_value_stays_and_joy_stops_at_100() {
        let mut g = baby();
        g.needs = Needs { food: 8, joy: 98, energy: 8, hygiene: 80 };
        g.train(Training::Bag, 0).unwrap();
        assert_eq!(g.needs, Needs { food: 5, joy: 100, energy: 5, hygiene: 80 });
        g.train(Training::Bag, 0).unwrap();
        assert_eq!((g.needs.energy, g.needs.food), (5, 5), "already at the floor stays there");
        g.needs.energy = 2;
        g.needs.food = 3;
        g.train(Training::Bag, 0).unwrap();
        assert_eq!((g.needs.energy, g.needs.food), (2, 3), "a value under the floor is not raised");
    }

    #[test]
    fn weight_never_goes_below_zero() {
        let mut g = baby();
        g.weight = 4;
        g.train(Training::Fishing, 18).unwrap();
        assert_eq!(g.weight, 0);
    }

    #[test]
    fn the_result_gives_bond_2_plus_a_sixth_of_the_gain_experience_and_the_daily_cap_holds() {
        let mut g = baby();
        g.bond = 10;
        let xp = g.xp;
        g.train(Training::Fishing, 12).unwrap();
        assert_eq!(g.bond, 10 + 2 + 2);
        assert_eq!(g.xp, xp + 12);
        let mut g = baby();
        g.bond = 10;
        g.train(Training::Fishing, 18).unwrap();
        assert_eq!(g.bond, 10 + 5);
        // the cap of 20 bond points a day stops it
        let mut g = baby();
        g.bond = 50;
        g.bond_today = BOND_DAILY_CAP;
        g.train(Training::Fishing, 18).unwrap();
        assert_eq!(g.bond, 50);
    }

    #[test]
    fn experience_equals_the_gain_and_can_raise_the_level() {
        let mut g = baby();
        g.xp = 95;
        let before = g.level();
        let t = g.train(Training::Fishing, 8).unwrap();
        assert_eq!(g.xp, 103);
        assert!(t.leveled_up && g.level() == before + 1);
        let t = g.train(Training::Fishing, 1).unwrap();
        assert!(!t.leveled_up);
    }

    #[test]
    fn training_stops_at_the_cap_but_bond_and_experience_still_count_the_earned_gain() {
        let mut g = baby();
        let cap = g.training_cap(Attribute::Strength);
        g.training[Attribute::Strength.index()] = cap - 2;
        let xp = g.xp;
        let t = g.train(Training::Fishing, 0).unwrap();
        assert_eq!((t.gain, t.trained), (0, 0));
        g.needs.energy = 100;
        let t = g.train_result(Attribute::Strength, 10, Training::Bag.costs(), 0).unwrap();
        assert_eq!((t.gain, t.trained), (10, 2));
        assert_eq!(g.training[Attribute::Strength.index()], cap);
        g.needs.energy = 100;
        let t = g.train_result(Attribute::Strength, 10, Training::Bag.costs(), 0).unwrap();
        assert_eq!((t.gain, t.trained), (10, 0));
        assert_eq!(g.xp, xp + 20);
    }

    #[test]
    fn a_tired_murloc_gives_less_in_the_ratio_of_the_energy_it_can_spend() {
        // the bag costs 24; with 20 energy there are 15 above the floor of 5 to spend
        let mut g = baby();
        g.needs.energy = 20;
        let t = g.train(Training::Bag, 40).unwrap();
        assert_eq!(t.gain, 10 * 15 / 24, "ten points for a full bag, 15 of 24 of the energy");
        assert_eq!(g.needs.energy, PLAY_GAME_FLOOR);
        assert_eq!(g.training[Attribute::Strength.index()], t.gain);
        // at the floor there is nothing to spend: the game gives nothing (and costs nothing)
        let t = g.train(Training::Bag, 40).unwrap();
        assert_eq!((t.gain, g.needs.energy), (0, PLAY_GAME_FLOOR));
        // a game that costs less than the energy above the floor is not cut
        let mut g = baby();
        g.needs.energy = 20;
        assert_eq!(g.train(Training::Meditation, 14).unwrap().gain, 7);
        assert_eq!(g.needs.energy, 5);
    }

    #[test]
    fn every_game_gives_about_the_same_training_per_energy_at_a_usual_score() {
        // bag 30 hits, 9 fish, 5 rounds, 12 beats: the points per energy are within a factor of
        // two of each other (the balance document, section 4)
        let per_energy: Vec<f64> = [(Training::Bag, 30), (Training::Fishing, 9), (Training::Runes, 5), (Training::Meditation, 12)]
            .iter()
            .map(|(k, score)| f64::from(k.gain(*score)) / f64::from(k.costs().energy))
            .collect();
        let (lo, hi) = per_energy.iter().fold((f64::MAX, 0.0f64), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
        assert!(hi < 2.0 * lo && lo > 0.25 && hi < 0.5, "{per_energy:?}");
    }

    #[test]
    fn an_egg_and_a_sleeper_refuse_and_nothing_changes() {
        let mut egg = Game::new(T0, Area::Durotar);
        let before = egg.clone();
        assert_eq!(egg.train(Training::Bag, 40), Err(ActionError::IsEgg));
        assert_eq!(egg, before);
        let mut g = baby();
        g.sleeping = true;
        let before = g.clone();
        for kind in Training::ALL {
            assert_eq!(g.train(kind, 40), Err(ActionError::Asleep));
        }
        assert_eq!(g, before);
    }

    #[test]
    fn a_gain_over_18_is_cut_to_18() {
        let mut g = baby();
        let t = g.train_result(Attribute::Spirit, 200, Training::Meditation.costs(), 0).unwrap();
        assert_eq!(t.gain, 18);
    }
}
