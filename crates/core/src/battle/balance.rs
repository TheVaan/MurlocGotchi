//! Balancing as tests: thousands of simulated fights per case, with fixed dice. The numbers and
//! the reasons are in `docs/planung/11-kampf-balance.md`; `cargo test -p murlocgotchi-core
//! balance_table -- --ignored --nocapture` prints the tables.
//!
//! What a fight is worth is strength times stamina squared, the dice are narrow and a fight is
//! a few turns, so the win rate is a steep function of how the two sides compare (a few percent
//! on the values moves a case from 20 to 80 percent). That is why an enemy follows the murloc
//! ([`Enemy::for_game`]): with fixed enemies a murloc that trained a little more or less than the
//! author thought would win everything or nothing. The tests below ask for bands, and for the
//! kinds that appear on the level, averaged: a single kind on a single level is a step.
use super::*;
use crate::enemies::{enemy_training, EnemyKind};
use crate::game::{Area, Stage};
use crate::rng::XorShift32;

const FIGHTS: u32 = 3000;

/// A baby of `level` with `potential` in every attribute and `training` points in each.
pub(super) fn player_points(level: u8, potential: u8, training: u8) -> Game {
    let mut g = Game::new(1_800_000_000, Area::ElwynnForest);
    g.stage = Stage::Baby;
    g.xp = (u32::from(level) - 1) * XP_PER_LEVEL;
    g.potential = [potential; ATTRIBUTE_COUNT];
    g.training = [training; ATTRIBUTE_COUNT];
    g
}

/// How the player chooses in a fight.
#[derive(Clone, Copy)]
pub(super) enum Policy {
    AlwaysAttack,
    /// Defend while the hit points are below this many percent, else attack.
    DefendBelow(u16),
    AlwaysDefend,
    /// Defend whenever the guard is ready (it strikes back), else attack.
    GuardWhenReady,
    /// Defend when the guard is ready, unless the next blow would finish the enemy.
    GuardUnlessKill,
}

/// The average blow of a side (the middle of the spread, no critical hit).
fn average_blow(level: u8, attack: u16, defense: u16) -> u32 {
    let base = (2 * u32::from(level) / 5 + 2) * BATTLE_MOVE_POWER * u32::from(attack) / u32::from(defense).max(1) / 50 + 2;
    base * (SPREAD_MIN + SPREAD_SPAN / 2) / SPREAD_DIVISOR
}

pub(super) fn policy_action(policy: Policy, b: &Battle) -> BattleAction {
    let mine = average_blow(b.player_level, b.player_strength, b.enemy.attribute_value(Attribute::Stamina));
    match policy {
        Policy::AlwaysAttack => BattleAction::Attack,
        Policy::DefendBelow(p) if b.player_hp() * 100 < b.player_max_hp() * p => BattleAction::Defend,
        Policy::AlwaysDefend => BattleAction::Defend,
        Policy::GuardWhenReady if b.guard_ready() => BattleAction::Defend,
        Policy::GuardUnlessKill if b.guard_ready() && u32::from(b.enemy_hp()) > mine => BattleAction::Defend,
        _ => BattleAction::Attack,
    }
}

#[derive(Debug, Default, Clone, Copy)]
struct Stats {
    fights: u32,
    wins: u32,
    turns: u32,
    min_turns: u32,
    max_turns: u32,
}

impl Stats {
    fn win_rate(&self) -> f64 {
        100.0 * f64::from(self.wins) / f64::from(self.fights)
    }
    fn avg_turns(&self) -> f64 {
        f64::from(self.turns) / f64::from(self.fights)
    }
}

fn simulate(game: &Game, enemy: Enemy, policy: Policy, seed: u32) -> Stats {
    simulate_with(game, enemy, policy, seed, (GUARD_COUNTER_PERCENT, GUARD_WAIT_TURNS))
}

fn simulate_with(game: &Game, enemy: Enemy, policy: Policy, seed: u32, guard: (u32, u8)) -> Stats {
    let mut rng = XorShift32::new(seed);
    let mut s = Stats { min_turns: u32::MAX, ..Stats::default() };
    for _ in 0..FIGHTS {
        let mut b = Battle::new(game, enemy).with_guard(guard.0, guard.1);
        while !b.is_over() {
            b.turn(policy_action(policy, &b), &mut rng);
        }
        s.fights += 1;
        s.turns += u32::from(b.turns());
        s.min_turns = s.min_turns.min(u32::from(b.turns()));
        s.max_turns = s.max_turns.max(u32::from(b.turns()));
        if b.outcome() == Some(BattleOutcome::Victory) {
            s.wins += 1;
        }
    }
    s
}

/// The mean over every kind that appears on `level` (enemies of the murloc's level, following it).
fn level_stats(g: &Game, level: u8, champion: bool, policy: Policy) -> (f64, f64) {
    let (mut win, mut turns, mut n) = (0.0, 0.0, 0.0);
    for (i, kind) in EnemyKind::ALL.iter().enumerate() {
        if kind.appears_on(level) {
            let s = simulate(g, Enemy::for_game(g, *kind, level, champion), policy, 500 + u32::from(level) * 8 + i as u32);
            win += s.win_rate();
            turns += s.avg_turns();
            n += 1.0;
        }
    }
    (win / n, turns / n)
}

/// The win rate of a murloc of about this `potential` (the mean of the potentials 2 below and
/// above as well: one case alone is a step function of the rounding of the values).
fn win(level: u8, potential: u8, training: u8) -> f64 {
    let rates: Vec<f64> = [potential - 2, potential, potential + 2].iter().map(|p| level_stats(&player_points(level, *p, training), level, false, Policy::AlwaysAttack).0).collect();
    rates.iter().sum::<f64>() / 3.0
}

/// The training a murloc has "at the usual pace" on `level`: the curve the enemies are built on.
fn usual(level: u8) -> u8 {
    enemy_training(level)
}

/// The levels the tests look at.
const LEVELS: [u8; 9] = [5, 8, 10, 15, 20, 30, 50, 75, 100];

#[test]
fn a_murloc_trained_at_the_usual_pace_wins_most_fights_but_not_all_on_every_level() {
    let mut sum = 0.0;
    for level in LEVELS {
        let w = win(level, 20, usual(level));
        assert!((25.0..=95.0).contains(&w), "level {level}: {w}");
        sum += w;
    }
    let mean = sum / LEVELS.len() as f64;
    assert!((52.0..=78.0).contains(&mean), "{mean}");
}

/// The mean win rate against one kind at the usual pace, over the levels of `LEVELS` it appears on
/// (the potentials 18, 20 and 22).
fn kind_win(kind: EnemyKind) -> f64 {
    let (mut sum, mut n) = (0.0, 0.0);
    for level in (5..=100u8).step_by(5) {
        if !kind.appears_on(level) {
            continue;
        }
        for potential in [18u8, 20, 22] {
            let g = player_points(level, potential, usual(level));
            sum += simulate(&g, Enemy::for_game(&g, kind, level, false), Policy::AlwaysAttack, 40 + u32::from(level)).win_rate();
            n += 1.0;
        }
    }
    sum / n
}

#[test]
fn each_kind_has_its_own_difficulty_the_kobold_is_the_easy_one_and_none_is_hopeless_or_a_walkover() {
    let rates: Vec<(EnemyKind, f64)> = EnemyKind::ALL.iter().map(|k| (*k, kind_win(*k))).collect();
    for (kind, w) in &rates {
        let band = if *kind == EnemyKind::Kobold { (72.0, 95.0) } else { (40.0, 85.0) };
        assert!((band.0..=band.1).contains(w), "{kind:?}: {w}");
    }
    let kobold = rates.iter().find(|r| r.0 == EnemyKind::Kobold).unwrap().1;
    assert!(rates.iter().all(|r| r.0 == EnemyKind::Kobold || r.1 + 3.0 < kobold), "{rates:?}");
}

#[test]
fn a_murloc_that_trained_to_the_cap_wins_clearly_more_but_the_fight_stays_a_risk() {
    let cap = crate::attributes::training_cap(20);
    let (mut more, mut less) = (0.0, 0.0);
    for level in [20u8, 30, 50, 75, 100] {
        let w = win(level, 20, cap);
        assert!((50.0..=92.0).contains(&w), "level {level}: {w}");
        more += w;
        less += win(level, 20, cap - 25);
    }
    assert!(more > less + 25.0, "{more} {less}");
    // far ahead of the usual pace at level 10 (the cap is twice the usual training there): a
    // clear edge, but the enemy follows and the dice still bite
    let w = win(10, 20, 89);
    assert!((75.0..=99.0).contains(&w), "{w}");
}

#[test]
fn a_murloc_without_training_is_weak_from_level_8_on() {
    for level in [8u8, 10, 15, 20, 30, 50, 75, 100] {
        let w = win(level, 20, 0);
        assert!(w <= 30.0, "level {level}: {w}");
    }
    // the first fights are easy on purpose
    assert!(win(1, 20, 0) >= 60.0);
}

#[test]
fn a_champion_is_clearly_harder_than_a_normal_enemy_but_can_be_beaten() {
    let (mut normal, mut champion) = (0.0, 0.0);
    for level in [10u8, 20, 30, 50, 100] {
        let g = player_points(level, 20, usual(level));
        let (n, _) = level_stats(&g, level, false, Policy::AlwaysAttack);
        let (c, _) = level_stats(&g, level, true, Policy::AlwaysAttack);
        assert!(c + 3.0 < n, "level {level}: {n} {c}");
        assert!(c >= 5.0, "level {level}: {c}");
        normal += n;
        champion += c;
    }
    let (normal, champion) = (normal / 5.0, champion / 5.0);
    assert!(champion + 15.0 < normal && champion >= 25.0, "{normal} {champion}");
}

#[test]
fn fights_take_a_plausible_number_of_turns_on_every_level() {
    for level in LEVELS {
        let g = player_points(level, 20, usual(level));
        for (i, kind) in EnemyKind::ALL.iter().enumerate() {
            if !kind.appears_on(level) {
                continue;
            }
            let s = simulate(&g, Enemy::for_game(&g, *kind, level, false), Policy::AlwaysAttack, 7 + i as u32);
            assert!((2.5..=11.0).contains(&s.avg_turns()), "{kind:?} on level {level}: {}", s.avg_turns());
            assert!(s.max_turns <= 25, "{kind:?} on level {level}: {}", s.max_turns);
        }
    }
}

#[test]
fn a_one_sided_defence_does_not_work_and_does_not_stall() {
    // with the guard, a player that only defends strikes back every third turn, so it is slowly
    // lost or even won, but it ends; the old spam of the defend choice (a halved hit, no blow)
    // is not a way to win
    for level in [10u8, 50] {
        let g = player_points(level, 20, usual(level));
        let (attack, _) = level_stats(&g, level, false, Policy::AlwaysAttack);
        let (always, turns) = level_stats(&g, level, false, Policy::AlwaysDefend);
        assert!(always + 15.0 < attack, "level {level}: {always} against {attack}");
        assert!(turns < 40.0, "level {level}: {turns}");
    }
}

#[test]
fn the_guard_pays_when_it_is_used_in_the_rhythm_and_is_no_walkover() {
    // a mean over a few levels (the murloc a little ahead of the pace, so the fights are open)
    let cases = [(10u8, 45u8), (20, 70), (50, 85), (100, 85)];
    let mean = |policy: Policy| -> f64 {
        cases
            .iter()
            .map(|&(level, training)| {
                let g = player_points(level, 20, training);
                level_stats(&g, level, false, policy).0
            })
            .sum::<f64>()
            / cases.len() as f64
    };
    let attack = mean(Policy::AlwaysAttack);
    let rhythm = mean(Policy::GuardWhenReady);
    let finishing = mean(Policy::GuardUnlessKill);
    let careless = mean(Policy::DefendBelow(40));
    // the guard is worth a few points, not a different game
    assert!(rhythm > attack + 5.0 && rhythm < attack + 25.0, "{attack} {rhythm}");
    // finishing the enemy instead of guarding is right
    assert!(finishing >= rhythm - 1.0, "{rhythm} {finishing}");
    // defending in a panic at low hit points does not pay (the guard is ready only now and then)
    assert!(careless < rhythm - 5.0, "{careless} {rhythm}");
}

#[test]
fn the_pool_the_screen_picks_from_gives_a_murloc_at_the_usual_pace_a_fair_fight() {
    let mut rng = XorShift32::new(2026);
    for level in [3u8, 10, 25, 60, 100] {
        let g = player_points(level, 20, usual(level));
        let (mut wins, mut fights) = (0u32, 0u32);
        for _ in 0..3000 {
            let mut b = Battle::new(&g, Enemy::pick(&g, &mut rng));
            while !b.is_over() {
                b.turn(BattleAction::Attack, &mut rng);
            }
            fights += 1;
            wins += u32::from(b.outcome() == Some(BattleOutcome::Victory));
        }
        let rate = 100.0 * f64::from(wins) / f64::from(fights);
        assert!((45.0..=85.0).contains(&rate), "level {level}: {rate}");
    }
}

/// Prints the tables of the document.
#[test]
#[ignore]
fn balance_table() {
    println!("== win percent (mean over the kinds on the level) by training, potential 20, always attack");
    println!("level | usual | training 0 10 20 40 60 80 89 | champion at cap | turns at the usual pace");
    for level in [1u8, 2, 3, 5, 8, 10, 15, 20, 30, 50, 75, 100] {
        let rates: Vec<String> = [0u8, 10, 20, 40, 60, 80, 89].iter().map(|t| format!("{:5.1}", win(level, 20, *t))).collect();
        let g = player_points(level, 20, 89);
        let (champion, _) = level_stats(&g, level, true, Policy::AlwaysAttack);
        let (_, turns) = level_stats(&player_points(level, 20, usual(level)), level, false, Policy::AlwaysAttack);
        println!("L{level:<3} | {:3} -> {:5.1} | {} | {champion:5.1} | {turns:.1}", usual(level), win(level, 20, usual(level)), rates.join(" "));
    }
    println!("== per kind at the usual pace (potential 20): win percent by level");
    for kind in EnemyKind::ALL {
        let row: Vec<String> = LEVELS
            .iter()
            .filter(|l| kind.appears_on(**l))
            .map(|&level| {
                let g = player_points(level, 20, usual(level));
                format!("L{level}:{:.0}", simulate(&g, Enemy::for_game(&g, kind, level, false), Policy::AlwaysAttack, 3).win_rate())
            })
            .collect();
        println!("{:>6} {}", kind.name(), row.join(" "));
    }
    println!("== per kind: mean win percent at the usual pace over the levels 5, 10, ... (potentials 18, 20, 22)");
    for kind in EnemyKind::ALL {
        println!("{:>6} {:.1}", kind.name(), kind_win(kind));
    }
    println!("== potential at the cap training: win percent (the enemy follows the murloc, so it hardly matters)");
    for level in [30u8, 100] {
        let cap = crate::attributes::training_cap(20);
        println!("L{level}: potential 8 {:.1}, 20 {:.1}, 31 {:.1}", win(level, 8, cap), win(level, 20, cap), win(level, 31, cap));
    }
    println!("== guard: win percent by policy (potential 20, murloc a little ahead of the pace)");
    let cases = [(10u8, 45u8), (20, 70), (50, 85), (100, 85)];
    for (label, policy) in [
        ("always attack", Policy::AlwaysAttack),
        ("guard when ready", Policy::GuardWhenReady),
        ("guard unless it finishes", Policy::GuardUnlessKill),
        ("defend below 40 percent", Policy::DefendBelow(40)),
        ("always defend", Policy::AlwaysDefend),
    ] {
        let row: Vec<String> = cases
            .iter()
            .map(|&(level, training)| {
                let (w, t) = level_stats(&player_points(level, 20, training), level, false, policy);
                format!("L{level}/T{training}: {w:5.1} ({t:4.1} turns)")
            })
            .collect();
        println!("{label:<26} {}", row.join(" | "));
    }
}

/// Which guards were tried (the counter strength and the wait), for the document.
#[test]
#[ignore]
fn explore_guard() {
    let cases = [(10u8, 45u8), (20, 70), (50, 85), (100, 85)];
    for (counter, wait) in [(50u32, 1u8), (50, 2), (60, 2), (60, 3), (70, 2), (70, 3), (80, 3), (100, 3)] {
        println!("counter {counter}% wait {wait}");
        for (label, policy) in [("attack", Policy::AlwaysAttack), ("guard when ready", Policy::GuardWhenReady), ("guard unless kill", Policy::GuardUnlessKill)] {
            let mut sum = 0.0;
            let mut row = String::new();
            for (level, training) in cases {
                let g = player_points(level, 20, training);
                let (mut w, mut n) = (0.0, 0.0);
                for (i, kind) in EnemyKind::ALL.iter().enumerate() {
                    if kind.appears_on(level) {
                        w += simulate_with(&g, Enemy::for_game(&g, *kind, level, false), policy, 800 + i as u32, (counter, wait)).win_rate();
                        n += 1.0;
                    }
                }
                row += &format!(" {:5.1}", w / n);
                sum += w / n;
            }
            println!("  {label:<18}|{row} | mean {:.1}", sum / cases.len() as f64);
        }
    }
}

/// Search helper (not part of the suite): for each kind, the strength and stamina percents (the
/// agility is kept) that give the win rate the kind should have, at the usual pace of play.
#[test]
#[ignore]
fn tune_profiles() {
    // (kind, agility percent, target win percent, strength range, stamina range)
    type Shape = (EnemyKind, u16, f64, (u16, u16), (u16, u16));
    let shapes: [Shape; 5] = [
        (EnemyKind::Kobold, 100, 85.0, (90, 110), (86, 104)),
        (EnemyKind::Wolf, 115, 75.0, (96, 116), (92, 106)),
        (EnemyKind::Spider, 122, 68.0, (122, 150), (76, 90)),
        (EnemyKind::Boar, 85, 62.0, (80, 110), (96, 118)),
        (EnemyKind::Crab, 70, 55.0, (84, 100), (100, 128)),
    ];
    let levels = [5u8, 10, 20, 50, 100];
    for (kind, agility, target, (s0, s1), (t0, t1)) in shapes {
        let mut best: Vec<(f64, u16, u16, Vec<i32>)> = Vec::new();
        for s in (s0..=s1).step_by(2) {
            for t in (t0..=t1).step_by(2) {
                let mut err = 0.0;
                let mut rates = Vec::new();
                for &level in &levels {
                    if !kind.appears_on(level) {
                        continue;
                    }
                    let g = player_points(level, 20, usual(level));
                    let e = Enemy::for_game_with_profile(&g, kind, level, [s, agility, t, 100, 100]);
                    let w = simulate(&g, e, Policy::AlwaysAttack, 9).win_rate();
                    err += (w - target) * (w - target);
                    rates.push(w as i32);
                }
                best.push((err / rates.len() as f64, s, t, rates));
            }
        }
        best.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        for b in &best[..3] {
            println!("{:?}: rms2 {:.0} [{}, {}, {}] {:?}", kind, b.0, b.1, agility, b.2, b.3);
        }
    }
}
