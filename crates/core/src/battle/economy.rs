//! Progression as a test: a bot plays the real [`Game`] day after day (care, training games,
//! fights, the light button) and the tests read off how long the levels and the training take.
//!
//! The bot is a model of a person, not a measurement: the scores of the games are typical numbers
//! (nobody has played the games on the board for this) and the time of an activity is the time
//! the screens take. What the tests pin down are the shapes (a casual player needs weeks, an
//! eager one days, nobody minutes), not exact days.
use super::*;
use super::balance::{policy_action, Policy};
use crate::actions::Training;
use crate::enemies::EnemyKind;
use crate::game::{Area, Catchup, Stage};
use crate::rng::XorShift32;

/// 2027-01-15 08:00 UTC.
const T0: u64 = 1_800_000_000;
const DAY: u64 = 86_400;

/// A typical score of each game (bag hits, fish, rounds, beats on the rhythm).
pub(super) fn typical_score(kind: Training) -> u32 {
    match kind {
        Training::Bag => 30,
        Training::Fishing => 9,
        Training::Runes => 5,
        Training::Meditation => 12,
    }
}

/// Seconds a game takes with the menu and the result screen.
fn game_seconds(kind: Training) -> u64 {
    match kind {
        Training::Bag => 10 + 12,
        Training::Fishing => 20 + 12,
        Training::Runes => 25 + 12,
        Training::Meditation => 15 + 12,
    }
}

/// How a person plays.
#[derive(Clone, Copy)]
pub(super) struct Habit {
    pub name: &'static str,
    /// The session starts, in minutes after midnight (UTC, the time zone of the game is 0).
    pub visits: &'static [u32],
    /// Puts the murloc to bed with the light button when leaving: it rests while the person is away.
    pub sleeps: bool,
    /// Of every four activities this many are fights, the others training games.
    pub fights_of_4: u32,
    /// The longest a session goes on, in seconds.
    pub max_session_s: u64,
}

pub(super) const CASUAL: Habit = Habit { name: "casual", visits: &[7 * 60 + 30], sleeps: false, fights_of_4: 2, max_session_s: 20 * 60 };
pub(super) const REGULAR: Habit = Habit { name: "regular", visits: &[7 * 60 + 30, 12 * 60 + 30, 19 * 60], sleeps: true, fights_of_4: 2, max_session_s: 20 * 60 };
pub(super) const EAGER: Habit = Habit { name: "eager", visits: &[8 * 60, 10 * 60, 12 * 60, 14 * 60, 16 * 60, 18 * 60, 20 * 60, 22 * 60], sleeps: true, fights_of_4: 2, max_session_s: 20 * 60 };
pub(super) const FIGHTER: Habit = Habit { name: "fighter", visits: &[7 * 60 + 30, 12 * 60 + 30, 19 * 60], sleeps: true, fights_of_4: 4, max_session_s: 20 * 60 };
pub(super) const TRAINER: Habit = Habit { name: "trainer", visits: &[7 * 60 + 30, 12 * 60 + 30, 19 * 60], sleeps: true, fights_of_4: 0, max_session_s: 20 * 60 };

/// What happened on the way.
#[derive(Debug, Default, Clone)]
pub(super) struct Course {
    /// The day (1 = the first) a level was first reached, for [`LEVEL_MARKS`].
    pub level_day: [Option<u32>; 7],
    /// Active minutes played until then.
    pub level_minutes: [u32; 7],
    /// The day the training is 90 percent of the caps, and the minutes played until then.
    pub trained_day: Option<u32>,
    pub trained_minutes: u32,
    pub fights: u32,
    pub wins: u32,
    /// Fights and wins by the level of the murloc, in the buckets of [`BUCKETS`].
    pub bucket_fights: [u32; 6],
    pub bucket_wins: [u32; 6],
    pub games: u32,
    pub active_s: u64,
    pub last: Option<Snapshot>,
    pub spec: Option<crate::Specialization>,
    pub values: [u16; 3],
    /// Snapshots at the end of days 1, 3, 7, 14, 30, 60, 90.
    pub snaps: Vec<(u32, Snapshot)>,
}

#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Snapshot {
    pub level: u8,
    pub xp: u32,
    pub training: [u8; ATTRIBUTE_COUNT],
    pub caps: [u8; ATTRIBUTE_COUNT],
}

/// The upper level of each bucket of the win rates.
pub(super) const BUCKETS: [u8; 6] = [5, 10, 20, 40, 70, 100];

pub(super) const LEVEL_MARKS: [u8; 7] = [5, 10, 20, 30, 50, 75, 100];

impl Course {
    fn note_fight(&mut self, won: bool, level: u8) {
        self.fights += 1;
        self.wins += u32::from(won);
        let b = BUCKETS.iter().position(|hi| level <= *hi).unwrap_or(5);
        self.bucket_fights[b] += 1;
        self.bucket_wins[b] += u32::from(won);
    }
}

fn snapshot(g: &Game) -> Snapshot {
    let mut s = Snapshot { level: g.level(), xp: g.xp, ..Snapshot::default() };
    for a in Attribute::ALL {
        s.training[a.index()] = g.training[a.index()];
        s.caps[a.index()] = g.training_cap(a);
    }
    s
}

fn trained_share(g: &Game) -> f64 {
    let (t, c) = Attribute::ALL.iter().fold((0u32, 0u32), |(t, c), a| (t + u32::from(g.training[a.index()]), c + u32::from(g.training_cap(*a))));
    f64::from(t) / f64::from(c)
}

/// The needs a person looks after at the start of a visit.
fn care(g: &mut Game, now: &mut u64, rng: &mut XorShift32, c: &mut Course) {
    let tick = |g: &mut Game, now: &mut u64, rng: &mut XorShift32, s: u64, c: &mut Course| {
        *now += s;
        c.active_s += s;
        g.advance(*now, Catchup::Live, rng);
    };
    if g.sleeping {
        let _ = g.toggle_light();
        tick(g, now, rng, 3, c);
    }
    for _ in 0..6 {
        if g.needs.food >= 60 {
            break;
        }
        let kind = if g.favorite_known { g.favorite_food } else { (g.egg_taps + g.needs.food) % FOOD_KINDS };
        if g.feed(kind).is_err() {
            break;
        }
        tick(g, now, rng, 4, c);
    }
    if g.poops > 0 || g.needs.hygiene < 50 {
        let _ = g.clean();
        tick(g, now, rng, 4, c);
    }
    for _ in 0..8 {
        if g.needs.joy >= 50 {
            break;
        }
        let _ = g.caress();
        tick(g, now, rng, 2, c);
    }
    if g.evolution_offered() {
        g.evolve();
    }
    if let Some(offer) = g.specialization_offer() {
        // a fighter takes the warrior when it is offered (the oracle's spells are not in yet)
        let choice = offer.choices().find(|s| *s == crate::Specialization::Warrior).or_else(|| offer.choices().next());
        if let Some(choice) = choice {
            g.specialize(choice);
        }
    }
}

/// The game of the attribute that is furthest from its cap (stamina has none).
fn pick_game(g: &Game) -> Training {
    let mut best = (f64::MAX, Training::Bag);
    for kind in Training::ALL {
        let a = kind.attribute();
        let share = f64::from(g.training[a.index()]) / f64::from(g.training_cap(a));
        if share < best.0 {
            best = (share, kind);
        }
    }
    best.1
}

/// One fight of the always-attacking bot; returns the seconds and whether it was won.
fn fight(g: &mut Game, rng: &mut XorShift32, policy: Policy) -> (u64, bool, u8) {
    let level = g.level();
    let mut b = Battle::new(g, Enemy::pick(g, rng));
    let enemy = *b.enemy();
    let mut turns = 0;
    while !b.is_over() {
        let action = policy_action(policy, &b);
        b.turn(action, rng);
        turns += 1;
    }
    let outcome = b.outcome().unwrap();
    let _ = g.finish_fight_against(&enemy, outcome, rng);
    (8 + turns * 33 / 10, outcome == BattleOutcome::Victory, level)
}

pub(super) fn play(habit: Habit, days: u32, seed: u32, policy: Policy) -> Course {
    let mut rng = XorShift32::new(seed);
    let mut g = Game::new(T0, Area::ElwynnForest);
    // hatch at once: the egg is not part of the progress
    g.tap_egg(&mut rng).unwrap();
    g.tap_egg(&mut rng).unwrap();
    g.tap_egg(&mut rng).unwrap();
    assert_eq!(g.stage, Stage::Baby);
    let day0 = T0 - 8 * 3600;
    let mut now = T0;
    let mut c = Course::default();
    for day in 1..=days {
        let base = day0 + u64::from(day - 1) * DAY;
        for &start in habit.visits {
            let at = base + u64::from(start) * 60;
            if at > now {
                g.set_screen_off(true);
                if habit.sleeps && !g.sleeping && !g.is_egg() {
                    let _ = g.toggle_light();
                }
                g.advance(at, Catchup::Offline, &mut rng);
                now = at;
            }
            g.set_screen_off(false);
            g.set_time_reference(now);
            let before = c.active_s;
            care(&mut g, &mut now, &mut rng, &mut c);
            let mut k = 0;
            while c.active_s - before < habit.max_session_s {
                let want_fight = k % 4 < habit.fights_of_4;
                let kind = pick_game(&g);
                let secs = if want_fight && g.can_fight().is_ok() {
                    let (s, won, level) = fight(&mut g, &mut rng, policy);
                    c.note_fight(won, level);
                    s
                } else if habit.fights_of_4 < 4 && g.can_play().is_ok() {
                    let _ = g.train(kind, typical_score(kind));
                    c.games += 1;
                    game_seconds(kind)
                } else if g.can_fight().is_ok() {
                    let (s, won, level) = fight(&mut g, &mut rng, policy);
                    c.note_fight(won, level);
                    s
                } else {
                    break;
                };
                k += 1;
                now += secs;
                c.active_s += secs;
                g.advance(now, Catchup::Live, &mut rng);
                if g.needs.food < 35 {
                    care(&mut g, &mut now, &mut rng, &mut c);
                }
                if g.evolution_offered() {
                    g.evolve();
                }
                if let Some(offer) = g.specialization_offer() {
                    let choice = offer.choices().find(|s| *s == crate::Specialization::Warrior).or_else(|| offer.choices().next());
                    if let Some(choice) = choice {
                        g.specialize(choice);
                    }
                }
            }
            for (i, mark) in LEVEL_MARKS.iter().enumerate() {
                if c.level_day[i].is_none() && g.level() >= *mark {
                    c.level_day[i] = Some(day);
                    c.level_minutes[i] = (c.active_s / 60) as u32;
                }
            }
            if c.trained_day.is_none() && trained_share(&g) >= 0.9 {
                c.trained_day = Some(day);
                c.trained_minutes = (c.active_s / 60) as u32;
            }
        }
        if [1, 3, 7, 14, 30, 60, 90, 120].contains(&day) {
            c.snaps.push((day, snapshot(&g)));
        }
        c.last = Some(snapshot(&g));
    }
    c.spec = g.specialization;
    c.values = [g.attribute_value(Attribute::Strength), g.attribute_value(Attribute::Agility), g.attribute_value(Attribute::Stamina)];
    let _ = EnemyKind::ALL;
    c
}

fn mean_days(courses: &[Course], pick: impl Fn(&Course) -> Option<u32>) -> String {
    let got: Vec<u32> = courses.iter().filter_map(&pick).collect();
    if got.len() < courses.len() {
        return format!("{}/{} reached", got.len(), courses.len());
    }
    format!("{:.0}", mean(&got))
}

fn mean(v: &[u32]) -> f64 {
    f64::from(v.iter().sum::<u32>()) / v.len() as f64
}

const DAYS: u32 = 150;

/// Six players of one habit (the same six potentials for every habit).
fn six(habit: Habit) -> Vec<Course> {
    (0..6).map(|i| play(habit, DAYS, 11 + i, Policy::AlwaysAttack)).collect()
}

/// The mean day a mark was reached; the test fails when a player did not reach it at all.
fn day_of(courses: &[Course], pick: impl Fn(&Course) -> Option<u32>) -> f64 {
    let got: Vec<u32> = courses.iter().map(|c| pick(c).expect("reached within the days played")).collect();
    mean(&got)
}

fn level_index(level: u8) -> usize {
    LEVEL_MARKS.iter().position(|l| *l == level).unwrap()
}

#[test]
fn the_levels_take_days_and_weeks_and_nobody_gets_them_in_a_day() {
    // (habit, the days to level 10, the days to level 100) as ranges; measured means in the document
    type Pace = (Habit, (f64, f64), (f64, f64));
    let expected: [Pace; 5] = [
        (CASUAL, (3.0, 9.0), (45.0, 85.0)),
        (REGULAR, (2.0, 6.0), (22.0, 50.0)),
        (EAGER, (1.5, 4.0), (11.0, 26.0)),
        (FIGHTER, (2.0, 6.0), (18.0, 40.0)),
        (TRAINER, (3.0, 9.0), (40.0, 75.0)),
    ];
    for (habit, (ten_lo, ten_hi), (cap_lo, cap_hi)) in expected {
        let c = six(habit);
        let ten = day_of(&c, |c| c.level_day[level_index(10)]);
        let cap = day_of(&c, |c| c.level_day[level_index(100)]);
        assert!((ten_lo..=ten_hi).contains(&ten), "{}: level 10 on day {ten}", habit.name);
        assert!((cap_lo..=cap_hi).contains(&cap), "{}: level 100 on day {cap}", habit.name);
        // hours of play, not minutes: the active time to the last level
        let hours = c.iter().map(|c| f64::from(c.level_minutes[level_index(100)])).sum::<f64>() / c.len() as f64 / 60.0;
        assert!((2.5..=7.5).contains(&hours), "{}: {hours} hours to level 100", habit.name);
    }
}

#[test]
fn the_training_is_complete_within_days_to_weeks_and_never_within_a_day() {
    let expected: [(Habit, (f64, f64)); 5] = [(CASUAL, (8.0, 20.0)), (REGULAR, (3.0, 8.0)), (EAGER, (2.0, 5.0)), (FIGHTER, (6.0, 16.0)), (TRAINER, (3.0, 8.0))];
    for (habit, (lo, hi)) in expected {
        let c = six(habit);
        let day = day_of(&c, |c| c.trained_day);
        assert!((lo..=hi).contains(&day), "{}: 90 percent of the caps on day {day}", habit.name);
        let minutes = mean(&c.iter().map(|c| c.trained_minutes).collect::<Vec<_>>());
        assert!((20.0..=240.0).contains(&minutes), "{}: {minutes} minutes", habit.name);
        // after it the training stays at the caps: the progress that goes on is the level
        let last = c[0].last.unwrap();
        assert!(last.training.iter().zip(last.caps).all(|(t, cap)| u32::from(*t) * 100 >= u32::from(cap) * 85), "{}", habit.name);
    }
}

#[test]
fn the_fights_of_the_bot_are_a_fair_risk_on_every_stretch_of_the_levels() {
    for habit in [CASUAL, REGULAR, EAGER, FIGHTER] {
        let c = six(habit);
        let (fights, wins): (u32, u32) = c.iter().fold((0, 0), |(f, w), c| (f + c.fights, w + c.wins));
        let rate = 100.0 * f64::from(wins) / f64::from(fights);
        assert!((60.0..=80.0).contains(&rate), "{}: {rate} percent of {fights} fights", habit.name);
        for b in 0..6 {
            let (f, w): (u32, u32) = c.iter().fold((0, 0), |(f, w), c| (f + c.bucket_fights[b], w + c.bucket_wins[b]));
            if f >= 80 {
                let r = 100.0 * f64::from(w) / f64::from(f);
                assert!((35.0..=95.0).contains(&r), "{} up to level {}: {r} percent of {f}", habit.name, BUCKETS[b]);
            }
        }
    }
}

#[test]
fn experience_comes_mostly_from_play_and_time_is_a_steady_share() {
    // a regular player: the time alone gives 96 points a day, the play a good deal more
    let c = &six(REGULAR)[0];
    let day7 = c.snaps.iter().find(|s| s.0 == 7).unwrap().1;
    let time_only = 7 * 24 * 60 / XP_TIME_MINUTES * XP_PER_TIME;
    assert!(day7.xp > 2 * time_only, "{} xp in a week, {time_only} of them from time", day7.xp);
    let share = 100 * time_only / day7.xp;
    assert!((10..=50).contains(&share), "time is {share} percent of the experience of the first week");
}

/// Prints the table for the document: `cargo test -p murlocgotchi-core progression_table -- --nocapture --ignored`.
#[test]
#[ignore]
fn progression_table() {
    for habit in [CASUAL, REGULAR, EAGER, FIGHTER, TRAINER] {
        let courses = six(habit);
        println!("== {}", habit.name);
        for (i, mark) in LEVEL_MARKS.iter().enumerate() {
            let min: f64 = courses.iter().map(|c| f64::from(c.level_minutes[i])).sum::<f64>() / courses.len() as f64;
            println!("  level {mark:>3}: day {} ({min:.0} min active)", mean_days(&courses, |c| c.level_day[i]));
        }
        let min: f64 = courses.iter().map(|c| f64::from(c.trained_minutes)).sum::<f64>() / courses.len() as f64;
        println!("  training 90%: day {} ({min:.0} min active)", mean_days(&courses, |c| c.trained_day));
        let n = courses.len() as f64;
        println!(
            "  per day: {:.1} fights ({:.0}% won), {:.1} games, {:.1} min active",
            courses.iter().map(|c| f64::from(c.fights)).sum::<f64>() / n / 150.0,
            100.0 * courses.iter().map(|c| f64::from(c.wins)).sum::<f64>() / courses.iter().map(|c| f64::from(c.fights).max(1.0)).sum::<f64>(),
            courses.iter().map(|c| f64::from(c.games)).sum::<f64>() / n / 150.0,
            courses.iter().map(|c| c.active_s as f64 / 60.0).sum::<f64>() / n / 150.0
        );
        println!("  final: {:?}", courses.iter().map(|c| (c.spec, c.values)).collect::<Vec<_>>());
        let win_by_bucket: Vec<String> = (0..6)
            .map(|b| {
                let f: u32 = courses.iter().map(|c| c.bucket_fights[b]).sum();
                let w: u32 = courses.iter().map(|c| c.bucket_wins[b]).sum();
                format!("<= L{}: {:.0}% ({f})", BUCKETS[b], 100.0 * f64::from(w) / f64::from(f.max(1)))
            })
            .collect();
        println!("  wins by level: {}", win_by_bucket.join(", "));
        // typical state at some days
        for (day, _) in &courses[0].snaps {
            let mean = |f: &dyn Fn(&Snapshot) -> f64| courses.iter().map(|c| f(&c.snaps.iter().find(|s| s.0 == *day).unwrap().1)).sum::<f64>() / n;
            println!(
                "    day {day:>3}: level {:5.1}  training avg {:5.1} (str {:.0} agi {:.0} sta {:.0} int {:.0} spi {:.0}) of cap {:.0}",
                mean(&|s| f64::from(s.level)),
                mean(&|s| s.training.iter().map(|t| f64::from(*t)).sum::<f64>() / 5.0),
                mean(&|s| f64::from(s.training[0])),
                mean(&|s| f64::from(s.training[1])),
                mean(&|s| f64::from(s.training[2])),
                mean(&|s| f64::from(s.training[3])),
                mean(&|s| f64::from(s.training[4])),
                mean(&|s| s.caps.iter().map(|t| f64::from(*t)).sum::<f64>() / 5.0)
            );
        }
    }
}

/// Prints what each source of experience and training gives per energy and per minute of play, at
/// a typical score (for the document): `cargo test -p murlocgotchi-core source_table -- --ignored --nocapture`.
#[test]
#[ignore]
fn source_table() {
    println!("source             energy  seconds  training  xp   training/energy  xp/energy  training/min  xp/min");
    for kind in Training::ALL {
        let gain = f64::from(kind.gain(typical_score(kind)));
        let energy = f64::from(kind.costs().energy);
        let secs = game_seconds(kind) as f64;
        println!(
            "{:<18} {energy:5.0}  {secs:7.0}  {gain:8.1}  {gain:3.0}  {:15.2}  {:9.2}  {:12.1}  {:6.1}",
            format!("{kind:?} (typ.)"),
            gain / energy,
            gain / energy,
            gain / secs * 60.0,
            gain / secs * 60.0
        );
    }
    // a fight: the win rate and the turns of a murloc at the usual pace (the balance table)
    for (win, turns) in [(0.68, 6.5), (0.5, 6.5)] {
        let energy = win * f64::from(WIN_ENERGY_COST) + (1.0 - win) * f64::from(DEFEAT_ENERGY_COST);
        let training = win * (f64::from(WIN_TRAINING_BASE) + 1.0);
        let xp = win * f64::from(WIN_XP) + (1.0 - win) * f64::from(DEFEAT_XP);
        let secs = 8.0 + turns * 3.3;
        println!(
            "{:<18} {energy:5.1}  {secs:7.0}  {training:8.1}  {xp:3.0}  {:15.2}  {:9.2}  {:12.1}  {:6.1}",
            format!("fight ({:.0}% won)", win * 100.0),
            training / energy,
            xp / energy,
            training / secs * 60.0,
            xp / secs * 60.0
        );
    }
    println!("time: {} xp an hour, {} a day, no energy", 60 / XP_TIME_MINUTES * XP_PER_TIME, 24 * 60 / XP_TIME_MINUTES * XP_PER_TIME);
}
