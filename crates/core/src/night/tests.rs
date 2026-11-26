use super::*;
use crate::game::{Catchup, Needs};
use crate::rng::Rng;

/// A UTC midnight.
const MIDNIGHT: u64 = 20_000 * 86_400;

fn at(hour: u64, minute: u64) -> u64 {
    MIDNIGHT + hour * 3600 + minute * 60
}

struct Fixed(u32);
impl Rng for Fixed {
    fn below(&mut self, n: u32) -> u32 {
        self.0.min(n - 1)
    }
}

/// A baby whose time reference is `now` (it hatched three minutes earlier).
fn baby_at(now: u64) -> Game {
    let mut g = Game::new(now - 180, Area::Durotar);
    g.advance(now, Catchup::Live, &mut Fixed(99));
    assert!(!g.is_egg());
    g
}

fn live_to(g: &mut Game, now: u64) {
    g.advance(now, Catchup::Live, &mut Fixed(99));
}

// ---- falling asleep ----

#[test]
fn with_the_screen_off_it_goes_to_sleep_exactly_at_midnight() {
    let mut g = baby_at(at(23, 0));
    g.set_screen_off(true);
    assert!(!g.sleeping, "not night yet");
    live_to(&mut g, at(23, 59));
    assert!(!g.sleeping);
    live_to(&mut g, at(0, 0) + 86_400);
    assert!(g.sleeping);
    assert_eq!(g.sleep_origin, SleepOrigin::Auto);
}

#[test]
fn nothing_wakes_it_at_six_in_the_morning() {
    let mut g = baby_at(at(23, 0));
    g.set_screen_off(true);
    live_to(&mut g, at(7, 0) + 86_400);
    assert!(g.sleeping, "it sleeps until the screen comes back on");
}

#[test]
fn turning_the_screen_on_wakes_a_murloc_the_night_rule_put_to_sleep() {
    let mut g = baby_at(at(23, 0));
    g.set_screen_off(true);
    live_to(&mut g, at(8, 0) + 86_400);
    g.set_screen_off(false);
    assert!(!g.sleeping);
    assert_eq!(g.sleep_origin, SleepOrigin::None);
}

#[test]
fn with_the_screen_on_it_never_falls_asleep_at_night() {
    let mut g = baby_at(at(23, 0));
    live_to(&mut g, at(7, 0) + 86_400);
    assert!(!g.sleeping);
}

#[test]
fn a_screen_off_by_day_does_not_put_it_to_sleep() {
    let mut g = baby_at(at(12, 0));
    g.set_screen_off(true);
    live_to(&mut g, at(13, 0));
    assert!(!g.sleeping);
}

#[test]
fn switching_the_screen_off_at_night_puts_it_to_sleep_at_once() {
    let mut g = baby_at(at(2, 0));
    g.set_screen_off(true);
    assert!(g.sleeping);
    assert_eq!(g.sleep_origin, SleepOrigin::Auto);
}

#[test]
fn an_egg_never_goes_to_sleep() {
    let mut g = Game::new(at(2, 0), Area::Mulgore);
    g.set_screen_off(true);
    assert!(!g.sleeping);
}

#[test]
fn without_a_clock_there_is_no_night_sleep() {
    let mut g = baby_at(at(2, 0));
    g.last_unix = 0;
    g.set_screen_off(true);
    assert!(!g.sleeping);
}

// ---- who may wake it ----

#[test]
fn a_murloc_sent_to_bed_by_the_player_is_not_woken_by_the_screen() {
    let mut g = baby_at(at(20, 0));
    g.toggle_light().unwrap();
    assert!(g.sleeping);
    g.set_screen_off(true);
    g.set_screen_off(false);
    // Outside the night the claim of the player is cleared at once (as in TamaPoke), but only
    // an `Auto` sleeper is woken by the screen, so this one keeps sleeping.
    assert!(g.sleeping);
}

#[test]
fn a_player_who_wakes_it_at_night_is_not_overruled_by_the_clock() {
    let mut g = baby_at(at(2, 0));
    g.set_screen_off(true);
    assert!(g.sleeping);
    g.toggle_light().unwrap(); // the player wakes it
    assert!(!g.sleeping);
    live_to(&mut g, at(5, 0));
    assert!(!g.sleeping, "the night rule does not put it back to bed");
    // The morning ends the player's say: the next night rule applies again.
    live_to(&mut g, at(6, 30));
    assert_eq!(g.sleep_origin, SleepOrigin::None);
    live_to(&mut g, at(23, 0));
    g.set_screen_off(true);
    live_to(&mut g, at(0, 5) + 86_400);
    assert!(g.sleeping);
}

#[test]
fn the_player_choice_to_sleep_survives_the_morning() {
    let mut g = baby_at(at(20, 0));
    g.toggle_light().unwrap();
    live_to(&mut g, at(12, 0) + 86_400);
    assert!(g.sleeping, "only the player wakes it");
    assert_eq!(g.sleep_origin, SleepOrigin::None, "the morning cleared the claim on the night");
}

// ---- while the device was off or asleep ----

#[test]
fn offline_with_the_screen_off_it_still_goes_to_bed_at_midnight() {
    let mut g = baby_at(at(23, 0));
    g.needs = Needs::START;
    g.set_screen_off(true);
    g.advance(at(7, 0) + 86_400, Catchup::Offline, &mut Fixed(99));
    assert!(g.sleeping);
    assert_eq!(g.sleep_origin, SleepOrigin::Auto);
    // 59 awake minutes with the offline floor, then rest: energy back to 100, the others
    // stay (they are already under the sleep floors or above them without falling further).
    assert_eq!(g.needs, Needs { food: 15, joy: 21, energy: 100, hygiene: 41 });
    assert_eq!(g.poops, 0);
}

#[test]
fn offline_with_the_screen_on_it_stays_awake_all_night() {
    let mut g = baby_at(at(23, 0));
    g.advance(at(7, 0) + 86_400, Catchup::Offline, &mut Fixed(99));
    assert!(!g.sleeping);
    assert_eq!(g.needs, Needs { food: 15, joy: 15, energy: 15, hygiene: 15 });
    assert_eq!(g.poops, 2); // 480 minutes / 240
}

// ---- time zone ----

#[test]
fn the_night_follows_the_time_zone_setting() {
    let mut g = baby_at(at(22, 0)); // 22:00 UTC
    g.set_timezone(120).unwrap(); // 00:00 local
    g.set_screen_off(true);
    assert!(g.sleeping);

    let mut g = baby_at(at(22, 0));
    g.set_screen_off(true);
    assert!(!g.sleeping, "22:00 at UTC is not night");
}

#[test]
fn an_invalid_time_zone_is_refused_and_changes_nothing() {
    let mut g = baby_at(at(12, 0));
    g.set_timezone(330).unwrap();
    assert_eq!(g.tz_offset_min, 330);
    assert_eq!(g.set_timezone(10), Err(InvalidTimezone));
    assert_eq!(g.set_timezone(900), Err(InvalidTimezone));
    assert_eq!(g.tz_offset_min, 330);
}

// ---- background ----

#[test]
fn the_background_is_night_when_the_clock_says_so_or_while_asleep() {
    let mut g = baby_at(at(12, 0));
    assert!(!g.background_is_night(at(12, 0)));
    assert!(g.background_is_night(at(21, 0)));
    assert!(g.background_is_night(at(5, 0)));
    g.sleeping = true;
    assert!(g.background_is_night(at(12, 0)), "sleeping forces night");
    g.sleeping = false;
    g.set_timezone(-360).unwrap();
    assert!(!g.background_is_night(at(23, 0)), "23:00 UTC is 17:00 in UTC-6: still day");
}

// ---- areas ----

#[test]
fn there_are_six_areas_with_stable_indexes() {
    assert_eq!(Area::ALL.len(), 6);
    for (i, a) in Area::ALL.iter().enumerate() {
        assert_eq!(a.index() as usize, i);
        assert_eq!(Area::from_index(i as u8), Some(*a));
    }
    assert_eq!(Area::from_index(6), None);
}

#[test]
fn changing_the_area_changes_nothing_but_the_area() {
    let mut g = baby_at(at(12, 0));
    let before = g.clone();
    g.set_area(Area::Tirisfal);
    assert_eq!(g.area, Area::Tirisfal);
    g.set_area(before.area);
    assert_eq!(g, before);
}
