use super::*;
use crate::game::{Area, Catchup, Needs};

const T0: u64 = 1_800_000_000;
const DAY: u64 = 86_400;

struct Fixed(u32);
impl Rng for Fixed {
    fn below(&mut self, n: u32) -> u32 {
        self.0.min(n - 1)
    }
}

/// A baby hatched with skin 1 and favourite food 1.
fn baby() -> Game {
    let mut g = Game::new(T0, Area::ElwynnForest);
    g.advance(T0 + 180, Catchup::Live, &mut Fixed(1));
    assert_eq!((g.skin, g.favorite_food), (1, 1));
    g
}

fn needs(food: u8, joy: u8, energy: u8, hygiene: u8) -> Needs {
    Needs { food, joy, energy, hygiene }
}

// ---- feeding ----

#[test]
fn a_plain_food_gives_25_food_and_nothing_else() {
    let mut g = baby();
    g.needs = needs(50, 60, 70, 80);
    let out = g.feed(0).unwrap();
    assert_eq!(g.needs, needs(75, 60, 70, 80));
    assert_eq!(out, Outcome::default());
    assert!(!g.favorite_known);
}

#[test]
fn the_favourite_food_gives_more_joy_a_heart_and_is_found_out() {
    let mut g = baby();
    g.needs = needs(50, 60, 70, 80);
    let out = g.feed(1).unwrap();
    assert_eq!(g.needs, needs(85, 70, 70, 80));
    assert!(out.heart && out.favorite_found);
    assert!(g.favorite_known);
    // Fed again: still loved, but no longer a discovery.
    g.needs.food = 50;
    let out = g.feed(1).unwrap();
    assert!(out.heart && !out.favorite_found);
}

#[test]
fn feeding_stops_at_100_and_a_full_murloc_refuses() {
    let mut g = baby();
    g.needs.food = 90;
    g.feed(0).unwrap();
    assert_eq!(g.needs.food, 100);
    let before = g.clone();
    assert_eq!(g.feed(0), Err(ActionError::Full));
    assert_eq!(g.feed(1), Err(ActionError::Full));
    assert_eq!(g.feed_candy(), Err(ActionError::Full));
    assert_eq!(g, before, "a refused action changes nothing");
}

#[test]
fn an_unknown_food_is_refused() {
    let mut g = baby();
    let before = g.clone();
    assert_eq!(g.feed(3), Err(ActionError::UnknownFood));
    assert_eq!(g, before);
}

#[test]
fn the_candy_gives_food_and_joy_but_adds_weight() {
    let mut g = baby();
    g.needs = needs(50, 60, 70, 80);
    g.feed_candy().unwrap();
    assert_eq!(g.needs, needs(60, 72, 70, 80));
    assert_eq!(g.weight, 12);
    g.needs.food = 50;
    g.weight = 95;
    g.feed_candy().unwrap();
    assert_eq!(g.weight, 100, "weight is capped");
}

// ---- playing ----

#[test]
fn the_simple_play_form_gives_joy_and_costs_energy_and_food() {
    let mut g = baby();
    g.needs = needs(50, 40, 50, 80);
    let out = g.play().unwrap();
    assert_eq!(g.needs, needs(45, 65, 40, 80));
    assert!(out.heart);
}

// ---- clean, caress ----

#[test]
fn the_bath_clears_the_poops_and_restores_hygiene() {
    let mut g = baby();
    g.poops = 3;
    g.needs.hygiene = 20;
    g.clean().unwrap();
    assert_eq!((g.poops, g.needs.hygiene), (0, 100));
}

#[test]
fn the_bath_also_works_while_asleep_but_not_for_an_egg() {
    let mut g = baby();
    g.sleeping = true;
    g.poops = 1;
    assert!(g.clean().is_ok());
    assert_eq!(g.poops, 0);
    let mut egg = Game::new(T0, Area::Mulgore);
    assert_eq!(egg.clean(), Err(ActionError::IsEgg));
}

#[test]
fn caressing_gives_5_joy_and_a_heart() {
    let mut g = baby();
    g.needs.joy = 50;
    let out = g.caress().unwrap();
    assert_eq!(g.needs.joy, 55);
    assert!(out.heart);
    g.needs.joy = 98;
    g.caress().unwrap();
    assert_eq!(g.needs.joy, 100);
}

// ---- refusals: egg and sleep ----

#[test]
fn an_egg_refuses_every_care_action_and_changes_nothing() {
    let mut g = Game::new(T0, Area::Durotar);
    let before = g.clone();
    assert_eq!(g.feed(0), Err(ActionError::IsEgg));
    assert_eq!(g.feed_candy(), Err(ActionError::IsEgg));
    assert_eq!(g.play(), Err(ActionError::IsEgg));
    assert_eq!(g.train(Training::Fishing, 10), Err(ActionError::IsEgg));
    assert_eq!(g.can_play(), Err(ActionError::IsEgg));
    assert_eq!(g.caress(), Err(ActionError::IsEgg));
    assert_eq!(g.clean(), Err(ActionError::IsEgg));
    assert_eq!(g.toggle_light(), Err(ActionError::IsEgg));
    assert_eq!(g, before);
}

#[test]
fn a_sleeping_murloc_refuses_feeding_playing_and_stroking() {
    let mut g = baby();
    g.sleeping = true;
    let before = g.clone();
    assert_eq!(g.feed(0), Err(ActionError::Asleep));
    assert_eq!(g.feed_candy(), Err(ActionError::Asleep));
    assert_eq!(g.play(), Err(ActionError::Asleep));
    assert_eq!(g.train(Training::Fishing, 10), Err(ActionError::Asleep));
    assert_eq!(g.can_play(), Err(ActionError::Asleep));
    assert_eq!(g.caress(), Err(ActionError::Asleep));
    assert_eq!(g, before);
}

// ---- sleep ----

#[test]
fn the_light_button_toggles_sleep_and_marks_the_player_as_the_cause() {
    let mut g = baby();
    assert!(!g.sleeping);
    g.toggle_light().unwrap();
    assert!(g.sleeping);
    assert_eq!(g.sleep_origin, SleepOrigin::Player);
    g.toggle_light().unwrap();
    assert!(!g.sleeping);
    assert_eq!(g.sleep_origin, SleepOrigin::Player, "the player's choice stays until morning");
}

// ---- the egg ----

#[test]
fn the_third_tap_hatches_the_egg_and_rolls_the_dice() {
    let mut g = Game::new(T0, Area::Teldrassil);
    assert_eq!(g.tap_egg(&mut Fixed(1)).unwrap(), Outcome::default());
    assert_eq!(g.tap_egg(&mut Fixed(1)).unwrap(), Outcome::default());
    assert!(g.is_egg());
    assert_eq!(g.egg_taps, 2);
    let out = g.tap_egg(&mut Fixed(1)).unwrap();
    assert!(out.hatched);
    assert_eq!(g.stage, Stage::Baby);
    assert_eq!((g.skin, g.favorite_food), (1, 1));
    assert_eq!(g.egg_taps, 0);
    assert_eq!(g.tap_egg(&mut Fixed(1)), Err(ActionError::NotEgg));
}

// ---- bond and streak ----

#[test]
fn the_first_care_of_the_day_adds_4_bond_and_actions_add_their_share() {
    let mut g = baby();
    g.feed(1).unwrap(); // favourite: bond +2, first care of the day: +4
    assert_eq!(g.bond, 6);
    assert_eq!(g.streak, 1);
    g.caress().unwrap(); // +1, no new day
    assert_eq!(g.bond, 7);
    assert_eq!(g.streak, 1);
}

#[test]
fn actions_add_at_most_20_bond_points_per_day() {
    let mut g = baby();
    for _ in 0..40 {
        g.needs.joy = 10;
        g.caress().unwrap();
    }
    // 1 for the first stroke (not counted against the cap) + 4 daily bonus + 20 capped.
    assert_eq!(g.bond, 25);
    assert_eq!(g.bond_today, 20);
}

#[test]
fn the_cap_starts_again_the_next_day() {
    let mut g = baby();
    for _ in 0..40 {
        g.caress().unwrap();
    }
    let bond = g.bond;
    g.last_unix += DAY;
    g.caress().unwrap();
    // New day: the stroke itself still meets the old cap (as in TamaPoke), only the +4 bonus
    // counts, and then the daily counter starts again.
    assert_eq!(g.bond, bond + 4);
    assert_eq!(g.bond_today, 0);
    assert_eq!(g.streak, 2);
}

#[test]
fn the_streak_counts_days_in_a_row_and_restarts_after_a_gap() {
    let mut g = baby();
    g.caress().unwrap();
    assert_eq!(g.streak, 1);
    g.caress().unwrap();
    assert_eq!(g.streak, 1, "the same day counts once");
    g.last_unix += DAY;
    g.caress().unwrap();
    assert_eq!(g.streak, 2);
    g.last_unix += 3 * DAY; // two days missed
    g.caress().unwrap();
    assert_eq!((g.streak, g.best_streak), (1, 2));
}

#[test]
fn without_a_clock_no_streak_is_counted() {
    let mut g = baby();
    g.last_unix = 0;
    g.caress().unwrap();
    assert_eq!((g.streak, g.last_care_day), (0, 0));
}

#[test]
fn tapping_the_egg_does_not_count_as_care() {
    let mut g = Game::new(T0, Area::Mulgore);
    g.tap_egg(&mut Fixed(0)).unwrap();
    assert_eq!((g.streak, g.bond), (0, 0));
}

// ---- fights ----

/// A baby that is allowed to fight: energy 70, and already cared for today (so the first care
/// of the day does not add its bond bonus and the numbers below are the fight's own).
fn fighter() -> Game {
    let mut g = baby();
    g.caress().unwrap();
    g.needs = needs(50, 60, 70, 80);
    g.bond = 10;
    g.bond_today = 0;
    g
}

#[test]
fn a_fight_needs_an_awake_murloc_with_at_least_20_energy() {
    let mut g = fighter();
    assert_eq!(g.can_fight(), Ok(()));
    g.needs.energy = 20;
    assert_eq!(g.can_fight(), Ok(()));
    g.needs.energy = 19;
    assert_eq!(g.can_fight(), Err(ActionError::TooTired));
    g.needs.energy = 80;
    g.sleeping = true;
    assert_eq!(g.can_fight(), Err(ActionError::Asleep));
    let egg = Game::new(T0, Area::Mulgore);
    assert_eq!(egg.can_fight(), Err(ActionError::IsEgg));
}

#[test]
fn a_victory_trains_an_attribute_gives_experience_and_bond_and_costs_energy() {
    let mut g = fighter();
    // the scripted dice: attribute number 1 (agility) of the five, then 3 + 1 points
    let r = g.finish_fight(BattleOutcome::Victory, &mut Fixed(1)).unwrap();
    assert_eq!(r, FightReward { trained: Some(Attribute::Agility), training: 4, xp: 20, leveled_up: false, heart: true });
    assert_eq!(g.training, [0, 4, 0, 0, 0]);
    assert_eq!(g.xp, 20);
    assert_eq!(g.bond, 12);
    assert_eq!(g.needs, needs(50, 60, 60, 80), "only the energy goes down: 10");
}

#[test]
fn a_victory_gives_three_to_five_points() {
    struct Rolls(u32);
    impl Rng for Rolls {
        fn below(&mut self, n: u32) -> u32 {
            // the first call picks the attribute (5 open), the second the extra points (3)
            if n == 3 { self.0 } else { 0 }
        }
    }
    for (roll, points) in [(0, 3), (1, 4), (2, 5)] {
        let mut g = fighter();
        let r = g.finish_fight(BattleOutcome::Victory, &mut Rolls(roll)).unwrap();
        assert_eq!(r.training, points);
    }
}

#[test]
fn a_victory_that_fills_the_level_up_reports_it() {
    let mut g = fighter();
    g.xp = 90;
    let r = g.finish_fight(BattleOutcome::Victory, &mut Fixed(0)).unwrap();
    assert!(r.leveled_up);
    assert_eq!(g.level(), 2);
}

#[test]
fn a_victory_only_trains_attributes_below_their_cap() {
    let mut g = fighter();
    let cap = g.training_cap(Attribute::Strength);
    for a in [Attribute::Strength, Attribute::Agility, Attribute::Stamina, Attribute::Intellect] {
        g.training[a.index()] = g.training_cap(a);
    }
    // whatever the dice say, the only one with room is spirit
    let r = g.finish_fight(BattleOutcome::Victory, &mut Fixed(3)).unwrap();
    assert_eq!(r.trained, Some(Attribute::Spirit));
    assert_eq!(g.training[Attribute::Strength.index()], cap);

    // the points are cut to the room that is left
    let mut g = fighter();
    for a in Attribute::ALL {
        g.training[a.index()] = g.training_cap(a);
    }
    g.training[Attribute::Stamina.index()] -= 2;
    let r = g.finish_fight(BattleOutcome::Victory, &mut Fixed(2)).unwrap();
    assert_eq!((r.trained, r.training), (Some(Attribute::Stamina), 2));

    // everything at the cap: no training, but the rest of the victory stays
    let mut g = fighter();
    for a in Attribute::ALL {
        g.training[a.index()] = g.training_cap(a);
    }
    let before = g.training;
    let r = g.finish_fight(BattleOutcome::Victory, &mut Fixed(0)).unwrap();
    assert_eq!((r.trained, r.training, r.xp), (None, 0, 20));
    assert_eq!(g.training, before);
    assert_eq!((g.xp, g.bond, g.needs.energy), (20, 12, 60));
}

#[test]
fn the_bond_of_a_victory_obeys_the_daily_cap() {
    let mut g = fighter();
    g.bond_today = BOND_DAILY_CAP;
    g.finish_fight(BattleOutcome::Victory, &mut Fixed(0)).unwrap();
    assert_eq!(g.bond, 10, "the cap of the day is used up");
    // the first fight of a new day counts for the care of the day, like the other actions
    let mut g = fighter();
    g.last_unix += DAY;
    g.finish_fight(BattleOutcome::Victory, &mut Fixed(0)).unwrap();
    assert_eq!(g.bond, 10 + WIN_BOND_GAIN + BOND_DAILY_BONUS);
    assert_eq!(g.streak, 2);
}

#[test]
fn a_defeat_gives_a_little_experience_and_costs_energy_and_hygiene_but_no_bond() {
    let mut g = fighter();
    let before = g.clone();
    let r = g.finish_fight(BattleOutcome::Defeat, &mut Fixed(0)).unwrap();
    assert_eq!(r, FightReward { trained: None, training: 0, xp: 5, leveled_up: false, heart: false });
    assert_eq!(g.xp, 5);
    assert_eq!(g.needs, needs(50, 60, 50, 75), "20 energy and 5 hygiene");
    assert_eq!((g.bond, g.training, g.stage, g.weight), (before.bond, before.training, before.stage, before.weight));
    assert_eq!(g.potential, before.potential, "no loss of values");
}

#[test]
fn a_defeat_does_not_push_a_need_below_zero() {
    let mut g = fighter();
    g.needs = needs(50, 60, 10, 3);
    g.finish_fight(BattleOutcome::Defeat, &mut Fixed(0)).unwrap();
    assert_eq!((g.needs.energy, g.needs.hygiene), (0, 0));
    let mut g = fighter();
    g.needs.energy = 5;
    g.finish_fight(BattleOutcome::Victory, &mut Fixed(0)).unwrap();
    assert_eq!(g.needs.energy, 0);
}

#[test]
fn fleeing_changes_nothing() {
    let mut g = fighter();
    let before = g.clone();
    let r = g.finish_fight(BattleOutcome::Fled, &mut Fixed(1)).unwrap();
    assert_eq!(r, FightReward::default());
    assert_eq!(g, before);
}

#[test]
fn the_result_of_a_fight_is_refused_for_an_egg_and_for_a_sleeper() {
    let mut egg = Game::new(T0, Area::Mulgore);
    assert_eq!(egg.finish_fight(BattleOutcome::Victory, &mut Fixed(0)), Err(ActionError::IsEgg));
    let mut g = fighter();
    g.sleeping = true;
    let before = g.clone();
    assert_eq!(g.finish_fight(BattleOutcome::Defeat, &mut Fixed(0)), Err(ActionError::Asleep));
    assert_eq!(g, before);
}

#[test]
fn a_victory_counts_as_care_and_a_defeat_does_not_the_decision_of_the_balance_document() {
    // the first victory of a day: the daily bonus, the streak and the bond of the fight itself
    let mut g = fighter();
    g.last_unix += DAY;
    g.finish_fight(BattleOutcome::Victory, &mut Fixed(0)).unwrap();
    assert_eq!((g.streak, g.bond), (2, 10 + WIN_BOND_GAIN + BOND_DAILY_BONUS));
    // a defeat leaves the day without care
    let mut g = fighter();
    let day = (g.last_unix / 86_400) as u32;
    g.last_unix += DAY;
    g.finish_fight(BattleOutcome::Defeat, &mut Fixed(0)).unwrap();
    assert_eq!((g.streak, g.bond, g.last_care_day), (1, 10, day));
}

#[test]
fn a_victory_over_a_champion_gives_twice_the_experience_and_nothing_else_changes() {
    use crate::enemies::{Enemy, EnemyKind};
    let normal = Enemy::new(EnemyKind::Boar, 5);
    let champion = Enemy::champion(EnemyKind::Boar, 5);
    let (mut a, mut b) = (fighter(), fighter());
    let ra = a.finish_fight_against(&normal, BattleOutcome::Victory, &mut Fixed(1)).unwrap();
    let rb = b.finish_fight_against(&champion, BattleOutcome::Victory, &mut Fixed(1)).unwrap();
    assert_eq!((ra.xp, rb.xp), (WIN_XP, WIN_XP * CHAMPION_XP_FACTOR));
    assert_eq!((a.training, a.bond, a.needs), (b.training, b.bond, b.needs));
    assert_eq!(b.xp, 40);
    // a defeat by a champion costs the same as a defeat by any other enemy
    let (mut a, mut b) = (fighter(), fighter());
    a.finish_fight_against(&normal, BattleOutcome::Defeat, &mut Fixed(0)).unwrap();
    b.finish_fight_against(&champion, BattleOutcome::Defeat, &mut Fixed(0)).unwrap();
    assert_eq!((a.xp, a.needs), (b.xp, b.needs));
}

#[test]
fn a_training_game_needs_15_energy_to_start() {
    let mut g = fighter();
    g.needs.energy = PLAY_MIN_ENERGY;
    assert_eq!(g.can_play(), Ok(()));
    g.needs.energy = PLAY_MIN_ENERGY - 1;
    assert_eq!(g.can_play(), Err(ActionError::TooTired));
    g.needs.energy = 100;
    g.sleeping = true;
    assert_eq!(g.can_play(), Err(ActionError::Asleep));
    assert_eq!(Game::new(T0, Area::Mulgore).can_play(), Err(ActionError::IsEgg));
}
