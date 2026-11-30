use super::*;
use crate::rng::XorShift32;

const T0: u64 = 1_800_000_000;
const MIN: u64 = 60;
const HOUR: u64 = 3600;
const DAY: u64 = 24 * HOUR;

/// Scripted dice: always the same number (clipped into range).
struct Fixed(u32);
impl Rng for Fixed {
    fn below(&mut self, n: u32) -> u32 {
        self.0.min(n - 1)
    }
}

/// Never poops (the roll is 99, a poop needs below 15).
fn no_poop() -> Fixed {
    Fixed(99)
}

/// A baby that has just hatched at `T0 + 3 min` (age 3).
fn baby() -> Game {
    let mut g = Game::new(T0, Area::ElwynnForest);
    let r = g.advance(T0 + 3 * MIN, Catchup::Live, &mut no_poop());
    assert!(r.hatched);
    g
}

fn advance_live(g: &mut Game, secs: u64, rng: &mut impl Rng) -> Advance {
    let now = g.last_unix + secs;
    g.advance(now, Catchup::Live, rng)
}

// ---- start, egg, hatching ----

#[test]
fn a_new_game_is_an_egg_with_the_start_needs() {
    let g = Game::new(T0, Area::Durotar);
    assert_eq!(g.stage, Stage::Egg);
    assert_eq!(g.area, Area::Durotar);
    assert_eq!(g.needs, Needs { food: 80, joy: 80, energy: 80, hygiene: 100 });
    assert_eq!(g.level(), 1);
    assert_eq!((g.poops, g.weight, g.care_mistakes), (0, 0, 0));
    assert!(!g.sleeping);
}

#[test]
fn an_egg_hatches_by_itself_after_three_minutes() {
    let mut g = Game::new(T0, Area::Mulgore);
    let r = g.advance(T0 + 2 * MIN, Catchup::Live, &mut no_poop());
    assert!(!r.hatched);
    assert_eq!(g.stage, Stage::Egg);
    let r = g.advance(T0 + 3 * MIN, Catchup::Live, &mut no_poop());
    assert!(r.hatched);
    assert_eq!(g.stage, Stage::Baby);
    assert_eq!(g.age_min, 3);
    assert_eq!(g.level(), 1);
}

#[test]
fn hatching_rolls_skin_and_favourite_food_from_the_dice() {
    let mut g = Game::new(T0, Area::Tirisfal);
    g.advance(T0 + 3 * MIN, Catchup::Live, &mut Fixed(1));
    assert_eq!((g.skin, g.favorite_food), (1, 1));
    assert!(!g.favorite_known);

    let mut g = Game::new(T0, Area::Tirisfal);
    g.advance(T0 + 3 * MIN, Catchup::Live, &mut Fixed(99)); // clipped to the last skin
    assert_eq!((g.skin, g.favorite_food), (SKIN_COUNT - 1, 2));
}

#[test]
fn needs_do_not_change_while_it_is_an_egg() {
    let mut g = Game::new(T0, Area::Mulgore);
    g.advance(T0 + 2 * MIN, Catchup::Live, &mut no_poop());
    assert_eq!(g.needs, Needs::START);
}

// ---- drain, awake ----

#[test]
fn ten_awake_minutes_drain_exactly_as_in_the_table() {
    let mut g = baby();
    advance_live(&mut g, 10 * MIN, &mut no_poop());
    assert_eq!(g.needs, Needs { food: 60, joy: 70, energy: 70, hygiene: 90 });
    assert_eq!(g.poops, 0);
}

#[test]
fn one_awake_hour_without_care_empties_food_and_joy() {
    let mut g = baby();
    advance_live(&mut g, HOUR, &mut no_poop());
    // food 80 - 2*60 -> 0; energy 80 - 60; hygiene 100 - 60;
    // joy: -1 for 25 min, then -3 (food below 30) -> 0 at minute 44.
    assert_eq!(g.needs, Needs { food: 0, joy: 0, energy: 20, hygiene: 40 });
}

#[test]
fn one_awake_day_without_care_ends_at_zero_with_a_mistake_every_hour() {
    let mut g = baby();
    let r = advance_live(&mut g, DAY, &mut no_poop());
    assert!(g.needs.all_zero());
    // The first mistake at minute 35 (food 10), then once per 60-minute cooldown: 24 in 1440 min.
    assert_eq!(g.care_mistakes, 24);
    assert_eq!(r.slip_ups, 24);
    assert_eq!(g.neglect_ticks, NEGLECT_LIMIT);
}

#[test]
fn joy_drains_faster_while_hygiene_is_low() {
    let mut g = baby();
    g.needs.hygiene = 31; // after this minute: 30 (not below 30, no extra)
    advance_live(&mut g, MIN, &mut no_poop());
    assert_eq!(g.needs.joy, 79);
    g.needs.hygiene = 30; // after this minute: 29 -> extra drain
    let before = g.needs.joy;
    advance_live(&mut g, MIN, &mut no_poop());
    assert_eq!(g.needs.joy, before - 3);
}

#[test]
fn a_poop_makes_hygiene_fall_faster_and_there_are_at_most_three() {
    let mut g = baby();
    let mut always = Fixed(0); // every roll is a poop
    advance_live(&mut g, MIN, &mut always);
    assert_eq!((g.poops, g.needs.hygiene), (1, 95)); // 100 - 1 - 4
    advance_live(&mut g, MIN, &mut always);
    assert_eq!((g.poops, g.needs.hygiene), (2, 86)); // 95 - 1 - 8
    advance_live(&mut g, MIN, &mut always);
    assert_eq!((g.poops, g.needs.hygiene), (3, 73)); // 86 - 1 - 12
    advance_live(&mut g, MIN, &mut always);
    assert_eq!((g.poops, g.needs.hygiene), (3, 60)); // stays at 3
}

#[test]
fn nothing_poops_while_food_is_low() {
    let mut g = baby();
    g.needs.food = 41; // after the drain: 39, not above 40
    advance_live(&mut g, MIN, &mut Fixed(0));
    assert_eq!(g.poops, 0);
}

#[test]
fn overweight_drains_extra_energy_and_weight_burns_every_third_minute() {
    let mut g = baby(); // age 3
    g.weight = 51;
    advance_live(&mut g, MIN, &mut no_poop()); // age 4
    assert_eq!(g.needs.energy, 78); // -1 and -1 extra
    assert_eq!(g.weight, 51); // 4 % 3 != 0
    advance_live(&mut g, 2 * MIN, &mut no_poop()); // ages 5, 6: burn at 6
    assert_eq!(g.weight, 50);
    // At 50 it is no longer overweight: the extra drain stops.
    let e = g.needs.energy;
    advance_live(&mut g, MIN, &mut no_poop());
    assert_eq!(g.needs.energy, e - 1);
}

#[test]
fn neglect_counts_only_while_every_need_is_zero_and_resets_when_one_is_not() {
    let mut g = baby();
    g.needs = Needs { food: 0, joy: 0, energy: 0, hygiene: 0 };
    advance_live(&mut g, 5 * MIN, &mut no_poop());
    assert_eq!(g.neglect_ticks, 5);
    g.needs.food = 10;
    advance_live(&mut g, MIN, &mut no_poop());
    assert_eq!(g.needs.food, 8);
    assert_eq!(g.neglect_ticks, 0);
}

#[test]
fn a_mistake_cools_the_bond_but_never_below_one() {
    let mut g = baby();
    g.bond = 5;
    g.needs.food = 10; // 8 after the drain: at or below the limit
    advance_live(&mut g, MIN, &mut no_poop());
    assert_eq!((g.care_mistakes, g.bond), (1, 4));
    // Cooldown: the next minutes do not count again.
    advance_live(&mut g, 10 * MIN, &mut no_poop());
    assert_eq!(g.care_mistakes, 1);
    let mut g = baby();
    g.bond = 1;
    g.needs.food = 10;
    advance_live(&mut g, MIN, &mut no_poop());
    assert_eq!(g.bond, 1);
}

// ---- unwell ----

#[test]
fn a_murloc_is_unwell_with_a_need_at_the_bottom_after_three_mistakes_and_well_again_when_fed() {
    let mut g = baby();
    g.needs.food = 5;
    assert!(!g.is_sick(), "hungry, but never neglected before");
    g.care_mistakes = SICK_MISTAKES - 1;
    assert!(!g.is_sick(), "two mistakes are not enough");
    g.care_mistakes = SICK_MISTAKES;
    assert!(g.is_sick());
    g.needs.food = MISTAKE_LIMIT + 1;
    assert!(!g.is_sick(), "fed above the limit: well again, nothing was saved");
    g.needs.food = MISTAKE_LIMIT;
    assert!(g.is_sick(), "the limit itself counts, like for a mistake");
}

#[test]
fn every_need_at_zero_for_half_an_hour_makes_it_unwell_even_without_mistakes() {
    let mut g = baby();
    g.needs = Needs { food: 0, joy: 0, energy: 0, hygiene: 0 };
    g.neglect_ticks = SICK_NEGLECT_MINUTES - 1;
    assert!(!g.is_sick());
    advance_live(&mut g, MIN, &mut no_poop());
    assert_eq!(g.neglect_ticks, SICK_NEGLECT_MINUTES);
    assert!(g.is_sick(), "half an hour with everything at zero, whatever the mistakes");
    g.needs.food = 60;
    g.needs.joy = 60;
    g.needs.energy = 60;
    g.needs.hygiene = 60;
    assert!(!g.is_sick(), "fed and washed it is well at once, before the count is over");
}

#[test]
fn an_egg_and_a_sleeper_are_never_unwell() {
    let mut g = baby();
    g.care_mistakes = SICK_MISTAKES;
    g.needs.food = 0;
    assert!(g.is_sick());
    g.sleeping = true;
    assert!(!g.is_sick());
    g.sleeping = false;
    g.stage = Stage::Egg;
    assert!(!g.is_sick());
}

#[test]
fn a_neglected_baby_gets_sick_by_itself_in_a_few_hours_and_evolving_starts_it_clean() {
    let mut g = baby();
    let mut sick_after = None;
    for minute in 1..=600u32 {
        advance_live(&mut g, MIN, &mut no_poop());
        if g.is_sick() {
            sick_after = Some(minute);
            break;
        }
    }
    let m = sick_after.expect("ten hours of neglect make it unwell");
    assert!((60..=240).contains(&m), "{m} minutes");
    g.needs = Needs { food: 90, joy: 90, energy: 90, hygiene: 90 };
    assert!(!g.is_sick(), "fed and washed it is well at once");
    // a clean slate after evolving
    g.xp = 100 * 40;
    g.care_mistakes = 5;
    assert!(g.evolve());
    assert_eq!(g.care_mistakes, 0);
    advance_live(&mut g, MIN, &mut no_poop()); // the count of the neglect starts over too
    g.needs.food = 0;
    assert!(!g.is_sick());
}

// ---- sleep ----

#[test]
fn one_sleeping_hour_rests_with_the_slow_drain() {
    let mut g = baby();
    g.sleeping = true;
    g.needs.energy = 10;
    advance_live(&mut g, HOUR, &mut Fixed(0));
    // 60 consecutive minutes contain 30 even ages (food, joy) and 20 multiples of 3 (hygiene).
    assert_eq!(g.needs, Needs { food: 50, joy: 50, energy: 100, hygiene: 80 });
    assert_eq!(g.poops, 0, "no poop in sleep");
    assert_eq!(g.care_mistakes, 0);
}

#[test]
fn a_sleeping_day_stops_at_the_floors_without_mistakes() {
    let mut g = baby();
    g.sleeping = true;
    advance_live(&mut g, DAY, &mut Fixed(0));
    assert_eq!(g.needs, Needs { food: 30, joy: 35, energy: 100, hygiene: 45 });
    assert_eq!(g.care_mistakes, 0);
}

#[test]
fn weight_still_burns_in_sleep() {
    let mut g = baby();
    g.sleeping = true;
    g.weight = 10;
    advance_live(&mut g, HOUR, &mut no_poop());
    assert_eq!(g.weight, 0); // 20 burns available, only 10 to burn
}

// ---- offline ----

#[test]
fn a_day_offline_falls_to_the_floor_of_15_without_mistakes() {
    let mut g = baby();
    let r = g.advance(g.last_unix + DAY, Catchup::Offline, &mut no_poop());
    assert_eq!(g.needs, Needs { food: 15, joy: 15, energy: 15, hygiene: 15 });
    assert_eq!(g.care_mistakes, 0);
    assert_eq!(g.poops, 3); // 1440 / 240 = 6, at most 3
    assert_eq!(r.minutes, 1440);
    assert_eq!(g.age_min, 3 + 1440);
}

#[test]
fn offline_drain_matches_the_table_for_a_short_time() {
    let mut g = baby();
    g.advance(g.last_unix + 10 * MIN, Catchup::Offline, &mut no_poop());
    assert_eq!(g.needs, Needs { food: 60, joy: 70, energy: 70, hygiene: 90 });
    assert_eq!(g.poops, 0); // 10 / 240 = 0
}

#[test]
fn offline_time_is_capped_at_two_weeks() {
    let mut g = baby();
    let now = g.last_unix + 30 * DAY;
    let r = g.advance(now, Catchup::Offline, &mut no_poop());
    assert_eq!(r.minutes, OFFLINE_MAX_MINUTES);
    assert_eq!(g.age_min, 3 + OFFLINE_MAX_MINUTES);
    assert_eq!(g.last_unix, now, "the reference moves to now, the rest is forgotten");
}

#[test]
fn a_sleeping_murloc_rests_while_the_device_is_off() {
    let mut g = baby();
    g.sleeping = true;
    g.advance(g.last_unix + DAY, Catchup::Offline, &mut Fixed(0));
    assert_eq!(g.needs, Needs { food: 30, joy: 35, energy: 100, hygiene: 45 });
    assert_eq!(g.poops, 0);
}

#[test]
fn an_offline_gap_under_two_minutes_is_left_for_later() {
    let mut g = baby();
    let before = g.clone();
    let r = g.advance(g.last_unix + MIN + 59, Catchup::Offline, &mut no_poop());
    assert_eq!(r.minutes, 0);
    assert_eq!(g, before, "state and reference untouched");
    // The same minutes count with the next, later call.
    let r = g.advance(before.last_unix + 5 * MIN, Catchup::Offline, &mut no_poop());
    assert_eq!(r.minutes, 5);
}

#[test]
fn an_egg_can_hatch_while_the_device_is_off_and_the_rest_counts_as_baby_time() {
    let mut g = Game::new(T0, Area::Teldrassil);
    let r = g.advance(T0 + 10 * MIN, Catchup::Offline, &mut Fixed(1));
    assert!(r.hatched);
    assert_eq!(g.stage, Stage::Baby);
    assert_eq!(g.age_min, 10);
    // Minutes 4 to 10 (7) were baby time, food 80 -> 80 - 14.
    assert_eq!(g.needs.food, 66);
}

#[test]
fn offline_does_not_burn_weight_or_evolve() {
    let mut g = baby();
    g.weight = 30;
    g.xp = 5 * XP_PER_LEVEL;
    g.needs = Needs { food: 100, joy: 100, energy: 100, hygiene: 100 };
    g.advance(g.last_unix + 5 * MIN, Catchup::Offline, &mut no_poop());
    assert_eq!(g.weight, 30);
    assert_eq!(g.stage, Stage::Baby, "evolution waits for the player");
}

// ---- time handling ----

#[test]
fn live_time_keeps_the_partial_minute_for_the_next_call() {
    let mut g = baby();
    let start = g.last_unix;
    let r = g.advance(start + 90, Catchup::Live, &mut no_poop());
    assert_eq!(r.minutes, 1);
    assert_eq!(g.last_unix, start + 60);
    let r = g.advance(start + 120, Catchup::Live, &mut no_poop());
    assert_eq!(r.minutes, 1);
    assert_eq!(g.age_min, 3 + 2);
}

#[test]
fn a_clock_that_jumps_back_applies_nothing_and_restarts_the_reference() {
    let mut g = baby();
    let before = g.clone();
    let r = g.advance(g.last_unix - DAY, Catchup::Live, &mut no_poop());
    assert!(r.time_went_back);
    assert_eq!(r.minutes, 0);
    assert_eq!(g.needs, before.needs);
    assert_eq!(g.age_min, before.age_min);
    assert_eq!(g.last_unix, before.last_unix - DAY);
    // Afterwards time runs normally from the new reference.
    let r = advance_live(&mut g, 2 * MIN, &mut no_poop());
    assert_eq!(r.minutes, 2);
}

#[test]
fn a_game_without_a_reference_starts_counting_at_the_first_call() {
    let mut g = Game::new(0, Area::Mulgore);
    let r = g.advance(T0, Catchup::Offline, &mut no_poop());
    assert_eq!((r.minutes, g.last_unix, g.age_min), (0, T0, 0));
    g.advance(T0 + 3 * MIN, Catchup::Live, &mut no_poop());
    assert_eq!(g.stage, Stage::Baby);
}

#[test]
fn the_same_time_applies_nothing() {
    let mut g = baby();
    let before = g.clone();
    g.advance(g.last_unix, Catchup::Live, &mut no_poop());
    assert_eq!(g, before);
}

// ---- level, evolution ----

#[test]
fn level_comes_from_experience_and_stops_at_one_hundred() {
    let mut g = baby();
    assert_eq!(g.level(), 1);
    g.xp = XP_PER_LEVEL - 1;
    assert_eq!(g.level(), 1);
    assert!(g.add_xp(1), "the 100th point is level 2");
    assert_eq!(g.level(), 2);
    assert!(!g.add_xp(5), "no new level");
    g.xp = 98 * XP_PER_LEVEL + 99;
    assert_eq!(g.level(), 99);
    g.xp = 99 * XP_PER_LEVEL;
    assert_eq!(g.level(), 100);
    g.xp = u32::MAX - 1;
    assert_eq!(g.level(), 100);
    g.add_xp(10);
    assert_eq!(g.xp, u32::MAX, "the points saturate, the level stays at 100");
}

#[test]
fn an_egg_earns_no_experience() {
    let mut g = Game::new(T0, Area::Teldrassil);
    assert!(!g.add_xp(500));
    assert_eq!(g.xp, 0);
}

#[test]
fn time_gives_one_point_per_15_minutes_live_and_offline_and_a_level_takes_about_a_day() {
    let mut g = baby();
    g.needs = Needs { food: 100, joy: 100, energy: 100, hygiene: 100 };
    let start = g.xp;
    let age = g.age_min;
    let r = advance_live(&mut g, 150 * MIN, &mut no_poop());
    assert_eq!(g.age_min, age + 150);
    let expected = (age + 150) / XP_TIME_MINUTES - age / XP_TIME_MINUTES;
    assert_eq!(g.xp - start, expected);
    assert!(!r.leveled_up);

    let mut off = baby();
    off.advance(off.last_unix + 1500 * MIN, Catchup::Offline, &mut no_poop());
    assert_eq!(off.xp, (off.age_min / XP_TIME_MINUTES), "1500 minutes offline give 100 points: a level");
    assert_eq!(off.level(), 2);

    // a murloc that does nothing needs 25 hours per level
    assert_eq!(XP_PER_LEVEL * XP_TIME_MINUTES / 60, 25);
}

/// A well cared-for baby of the given level.
fn baby_at_level(level: u32) -> Game {
    let mut g = baby();
    g.xp = (level - 1) * XP_PER_LEVEL;
    g.needs = Needs { food: 100, joy: 100, energy: 100, hygiene: 100 };
    g
}

#[test]
fn evolution_needs_level_5_plus_the_mistakes_and_every_need_at_40() {
    let mut g = baby_at_level(4);
    assert!(!g.can_evolve());
    let mut g5 = baby_at_level(5);
    assert!(g5.can_evolve());
    g5.needs.joy = 39;
    assert!(!g5.can_evolve());
    g5.needs.joy = 40;
    assert!(g5.can_evolve());

    g = baby_at_level(5);
    g.care_mistakes = 2;
    assert!(!g.can_evolve(), "two mistakes push it to level 7");
    g.xp = 5 * XP_PER_LEVEL; // level 6
    assert!(!g.can_evolve());
    g.xp = 6 * XP_PER_LEVEL; // level 7
    assert!(g.can_evolve());
}

#[test]
fn evolution_is_never_automatic_and_never_in_sleep_or_for_an_egg() {
    let mut g = baby_at_level(20);
    advance_live(&mut g, MIN, &mut no_poop());
    assert_eq!(g.stage, Stage::Baby, "time alone never evolves it");
    g.sleeping = true;
    assert!(!g.can_evolve());
    assert!(!g.evolve());
    let egg = Game::new(T0, Area::Mulgore);
    assert!(!egg.can_evolve());
}

#[test]
fn evolving_turns_the_baby_into_a_murloc_once() {
    let mut g = baby_at_level(16);
    assert!(g.evolve());
    assert_eq!(g.stage, Stage::Murloc);
    assert!(!g.can_evolve(), "a murloc does not evolve again in phase 1");
    assert!(!g.evolve());
}

#[test]
fn declining_the_evolution_offers_it_again_at_the_next_level() {
    let mut g = baby_at_level(5);
    assert!(g.evolution_offered());
    g.decline_evolution();
    assert!(g.can_evolve());
    assert!(!g.evolution_offered());
    g.xp = 5 * XP_PER_LEVEL; // level 6
    assert!(g.evolution_offered());
}

// ---- limits ----

#[test]
fn needs_stay_between_0_and_100_over_long_runs() {
    let mut g = baby();
    let mut rng = XorShift32::new(1234);
    for step in 0..2000u64 {
        // Alternate sleep and wake so both rule sets run, with random poops.
        g.sleeping = (step / 100) % 2 == 0;
        advance_live(&mut g, 5 * MIN, &mut rng);
        let n = g.needs;
        assert!(n.food <= 100 && n.joy <= 100 && n.energy <= 100 && n.hygiene <= 100);
        assert!(g.poops <= MAX_POOPS);
    }
}

#[test]
fn drop_to_never_goes_below_the_floor_and_keeps_values_under_it() {
    assert_eq!(drop_to(50, 2, 15), 48);
    assert_eq!(drop_to(16, 2, 15), 15);
    assert_eq!(drop_to(15, 2, 15), 15);
    assert_eq!(drop_to(10, 2, 15), 10);
}

// ---- attributes ----

#[test]
fn hatching_rolls_a_potential_for_every_attribute_and_leaves_the_training_empty() {
    let mut g = Game::new(T0, Area::Teldrassil);
    assert_eq!(g.potential, [POTENTIAL_DEFAULT; ATTRIBUTE_COUNT], "an egg has the default");
    g.advance(T0 + 3 * MIN, Catchup::Live, &mut XorShift32::new(77));
    assert_eq!(g.stage, Stage::Baby);
    assert!(g.potential.iter().all(|p| (POTENTIAL_MIN..=POTENTIAL_MAX).contains(p)), "{:?}", g.potential);
    assert!(g.potential.iter().any(|p| *p != g.potential[0]), "the five are rolled one by one: {:?}", g.potential);
    assert_eq!(g.training, [0; ATTRIBUTE_COUNT]);
    // the same dice give the same potentials, other dice other ones
    let mut again = Game::new(T0, Area::Teldrassil);
    again.advance(T0 + 3 * MIN, Catchup::Live, &mut XorShift32::new(77));
    assert_eq!(again.potential, g.potential);
    let mut other = Game::new(T0, Area::Teldrassil);
    other.advance(T0 + 3 * MIN, Catchup::Live, &mut XorShift32::new(78));
    assert_ne!(other.potential, g.potential);
}

#[test]
fn the_bond_of_the_last_one_improves_the_roll_and_a_new_game_rolls_without_a_bonus() {
    let mut loved = Game::new(T0, Area::Teldrassil);
    loved.bond = 100;
    assert_eq!(loved.care_bonus(), 4);
    loved.advance(T0 + 3 * MIN, Catchup::Live, &mut Fixed(0));
    assert_eq!(loved.potential, [POTENTIAL_MIN + 2; ATTRIBUTE_COUNT], "bonus 4 gives +2 on the lowest dice");
    assert_eq!(loved.bond, 0, "the bond starts over after hatching");

    let mut fresh = Game::new(T0, Area::Teldrassil);
    assert_eq!(fresh.care_bonus(), 0);
    fresh.advance(T0 + 3 * MIN, Catchup::Live, &mut Fixed(0));
    assert_eq!(fresh.potential, [POTENTIAL_MIN; ATTRIBUTE_COUNT]);
}

#[test]
fn the_value_of_an_attribute_grows_with_level_and_training_and_the_hit_points_are_the_stamina() {
    let mut g = baby_at_level(16);
    g.potential = [20; ATTRIBUTE_COUNT];
    assert_eq!(g.attribute_value(Attribute::Strength), 29);
    assert_eq!(g.max_hp(), 29);
    g.training[Attribute::Stamina.index()] = 40;
    assert_eq!(g.attribute_value(Attribute::Stamina), 69);
    assert_eq!(g.max_hp(), 69);
    assert_eq!(g.attribute_value(Attribute::Agility), 29, "the others are untouched");
}

#[test]
fn training_stops_at_the_cap_and_reports_what_went_in() {
    let mut g = baby();
    g.potential = [8, 8, 31, 31, 31];
    assert_eq!(g.training_cap(Attribute::Strength), 77);
    assert_eq!(g.training_cap(Attribute::Intellect), 100);
    assert_eq!(g.add_training(Attribute::Strength, 18), 18);
    assert_eq!(g.training[Attribute::Strength.index()], 18);
    g.training[Attribute::Strength.index()] = 70;
    assert_eq!(g.add_training(Attribute::Strength, 18), 7, "only the room up to 77");
    assert_eq!(g.add_training(Attribute::Strength, 18), 0, "at the cap");
    assert_eq!(g.training[Attribute::Strength.index()], 77);
    assert_eq!(g.training[Attribute::Agility.index()], 0, "other attributes are not touched");
    let mut egg = Game::new(T0, Area::Teldrassil);
    assert_eq!(egg.add_training(Attribute::Strength, 5), 0, "an egg cannot train");
}

#[test]
fn stamina_trains_by_itself_one_point_an_hour_while_asleep_or_well_looked_after() {
    let full = Needs { food: 100, joy: 100, energy: 100, hygiene: 100 };
    let stamina = Attribute::Stamina.index();

    // awake with every need up: one point per hour of age (the needs are refilled every minute)
    let mut g = baby();
    for _ in 0..5 * 60 {
        g.needs = full;
        advance_live(&mut g, MIN, &mut no_poop());
    }
    assert_eq!(g.training[stamina], 5, "5 hours");
    assert_eq!(g.training[Attribute::Strength.index()], 0, "only stamina trains by itself");

    // awake with one need below 40: nothing
    let mut weak = baby();
    for _ in 0..3 * 60 {
        weak.needs = Needs { food: 39, ..full };
        advance_live(&mut weak, MIN, &mut no_poop());
    }
    assert_eq!(weak.training[stamina], 0);

    // asleep: whatever the needs are
    let mut sleeper = baby();
    sleeper.sleeping = true;
    sleeper.sleep_origin = SleepOrigin::Player;
    sleeper.needs = Needs { food: 35, joy: 40, energy: 5, hygiene: 50 };
    advance_live(&mut sleeper, 180 * MIN, &mut no_poop());
    assert!(sleeper.sleeping);
    assert_eq!(sleeper.training[stamina], 3, "3 hours of sleep");
}

#[test]
fn stamina_also_trains_while_the_device_is_off_and_stops_at_its_cap() {
    let mut g = baby();
    g.potential = [8; ATTRIBUTE_COUNT];
    g.training[Attribute::Stamina.index()] = 76;
    g.sleeping = true;
    g.sleep_origin = SleepOrigin::Player;
    g.advance(g.last_unix + 10 * 60 * MIN, Catchup::Offline, &mut no_poop());
    assert_eq!(g.training[Attribute::Stamina.index()], 77, "capped at 77 for potential 8");
}

// ---- the skin pool ----

/// The skin a game hatches with for a pool and a scripted die.
fn hatched_skin(pool: u8, die: u32) -> u8 {
    let mut g = Game::new(T0, Area::Tirisfal);
    g.set_skin_pool(pool);
    g.advance(T0 + 3 * MIN, Catchup::Live, &mut Fixed(die));
    g.skin
}

#[test]
fn only_the_skins_in_the_pool_can_hatch_and_each_is_equally_likely() {
    // skins 1, 4 and 5 installed
    let pool = 0b0011_0010;
    assert_eq!([0, 1, 2].map(|d| hatched_skin(pool, d)), [1, 4, 5]);
    assert_eq!(hatched_skin(pool, 99), 5, "a die beyond the end is clipped to the last one");
    // a single skin: always that one
    assert_eq!([0, 1, 5].map(|d| hatched_skin(0b0001_0000, d)), [4, 4, 4]);
    // all skins: the die is the skin, as before the pool existed
    assert_eq!([0, 3, 5].map(|d| hatched_skin(SKIN_POOL_ALL, d)), [0, 3, 5]);
    // each of the real dice gives a skin of the pool
    let mut rng = XorShift32::new(9);
    for _ in 0..200 {
        let mut g = Game::new(T0, Area::Tirisfal);
        g.set_skin_pool(pool);
        g.advance(T0 + 3 * MIN, Catchup::Live, &mut rng);
        assert!([1, 4, 5].contains(&g.skin), "{}", g.skin);
    }
}

#[test]
fn an_empty_pool_and_bits_beyond_the_skin_count_hatch_skin_0() {
    assert_eq!(hatched_skin(0, 3), 0);
    // the bits of the removed colors gray and black (6 and 7) are ignored, alone or with others
    assert_eq!(hatched_skin(0b1100_0000, 0), 0);
    assert_eq!(hatched_skin(0b1100_0000, 5), 0);
    assert_eq!([0, 1, 2].map(|d| hatched_skin(0b1100_0100, d)), [2, 2, 2]);
    assert_eq!(hatched_skin(u8::MAX, 99), SKIN_COUNT - 1, "bit 5 is skin 5, the last of 6");
}

#[test]
fn a_skin_chosen_for_the_egg_stays_through_hatching() {
    let mut g = Game::new(T0, Area::Tirisfal);
    g.set_skin_pool(0b0011_0010);
    g.choose_skin(&mut Fixed(1));
    assert_eq!(g.skin, 4, "the second skin of the pool");
    // other dice at hatching change nothing, only the favourite food is rolled then
    g.advance(T0 + 3 * MIN, Catchup::Live, &mut Fixed(0));
    assert_eq!((g.stage, g.skin), (Stage::Baby, 4));
    // without a choice the skin is rolled at hatching as before
    let mut g = Game::new(T0, Area::Tirisfal);
    g.advance(T0 + 3 * MIN, Catchup::Live, &mut Fixed(1));
    assert_eq!(g.skin, 1);
}

// ---- specialization ----

/// A well cared-for murloc of the given level with equal potential in every attribute.
fn murloc_at_level(level: u32) -> Game {
    let mut g = baby_at_level(level);
    g.stage = Stage::Murloc;
    g.care_mistakes = 0;
    g.potential = [20; ATTRIBUTE_COUNT];
    g
}

#[test]
fn the_specialization_is_offered_from_level_10_to_an_awake_well_looked_after_murloc() {
    assert!(murloc_at_level(10).specialization_offer().is_some());
    assert!(murloc_at_level(9).specialization_offer().is_none(), "too young");
    let mut g = murloc_at_level(10);
    g.needs.joy = 39;
    assert!(g.specialization_offer().is_none(), "a need below 40");
    let mut g = murloc_at_level(10);
    g.sleeping = true;
    assert!(g.specialization_offer().is_none(), "asleep");
    let mut g = murloc_at_level(10);
    g.stage = Stage::Baby;
    assert!(g.specialization_offer().is_none(), "a baby evolves first");
    // each care mistake since evolving adds a level
    let mut g = murloc_at_level(10);
    g.care_mistakes = 2;
    assert!(g.specialization_offer().is_none());
    g.xp = 11 * XP_PER_LEVEL;
    assert!(g.specialization_offer().is_some(), "level 12 with two mistakes");
}

#[test]
fn the_strongest_pair_is_recommended_and_close_ones_are_offered_too() {
    let mut g = murloc_at_level(10);
    // all equal: strength sits in two pairs, but every sum is the same; the order of the list wins
    let offer = g.specialization_offer().unwrap();
    assert_eq!(offer.recommended(), Specialization::Warrior);
    assert_eq!(offer.len(), 3, "equal sums are all within 10 percent");
    // a clear winner: intellect and spirit trained high, the others untouched
    g.training[Attribute::Intellect.index()] = 60;
    g.training[Attribute::Spirit.index()] = 60;
    let offer = g.specialization_offer().unwrap();
    assert_eq!(offer.recommended(), Specialization::Oracle);
    assert_eq!(offer.len(), 1, "the others are far behind");
    // two close ones: warrior pair 2 x (11+10+2+train) against tidehunter's
    let mut g = murloc_at_level(10);
    g.training = [30, 28, 30, 0, 0]; // strength, agility, stamina, ...
    let offer = g.specialization_offer().unwrap();
    assert!(offer.contains(Specialization::Warrior) && offer.contains(Specialization::Tidehunter), "{:?}", offer.choices().collect::<Vec<_>>());
    assert!(!offer.contains(Specialization::Oracle));
    assert_eq!(offer.recommended(), Specialization::Warrior);
}

#[test]
fn choosing_gives_the_pair_a_bonus_and_closes_the_offer() {
    let mut g = murloc_at_level(10);
    let before = [Attribute::Strength, Attribute::Agility, Attribute::Stamina, Attribute::Intellect, Attribute::Spirit].map(|a| g.attribute_value(a));
    assert!(!g.specialize_unoffered_for_test(), "a choice outside the offer is refused");
    assert!(g.specialize(Specialization::Warrior));
    assert_eq!(g.specialization, Some(Specialization::Warrior));
    let after = [Attribute::Strength, Attribute::Agility, Attribute::Stamina, Attribute::Intellect, Attribute::Spirit].map(|a| g.attribute_value(a));
    assert_eq!(after[0], before[0] + SPECIALIZATION_BONUS, "strength");
    assert_eq!(after[2], before[2] + SPECIALIZATION_BONUS, "stamina");
    assert_eq!((after[1], after[3], after[4]), (before[1], before[3], before[4]), "the others stay");
    assert_eq!(g.max_hp(), after[2], "the hit points are the boosted stamina");
    assert!(g.specialization_offer().is_none() && !g.can_specialize(), "once is enough");
    assert!(!g.specialize(Specialization::Oracle));
}

#[test]
fn putting_it_off_brings_the_offer_back_at_the_next_level() {
    let mut g = murloc_at_level(10);
    assert!(g.specialization_offer().is_some());
    g.decline_specialization();
    assert!(g.can_specialize() && g.specialization_offer().is_none());
    g.xp = 10 * XP_PER_LEVEL; // level 11
    assert!(g.specialization_offer().is_some());
}

#[test]
fn evolving_starts_the_care_mistakes_over() {
    let mut g = baby_at_level(30);
    g.care_mistakes = 7;
    assert!(g.evolve());
    assert_eq!(g.care_mistakes, 0);
}
