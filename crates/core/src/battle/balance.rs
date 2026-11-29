//! Balancing as tests: thousands of simulated fights per case.
use super::*;
use crate::enemies::EnemyKind;
use crate::game::{Area, Stage};
use crate::rng::XorShift32;

const FIGHTS: u32 = 4000;

/// A baby of `level` with `potential` in every attribute and `training` points in each
/// (a share of the cap, in percent).
fn player(level: u8, potential: u8, training_percent: u32) -> Game {
    let mut g = Game::new(1_800_000_000, Area::ElwynnForest);
    g.stage = Stage::Baby;
    g.xp = (u32::from(level) - 1) * XP_PER_LEVEL;
    g.potential = [potential; ATTRIBUTE_COUNT];
    let cap = u32::from(crate::attributes::training_cap(potential));
    g.training = [(cap * training_percent / 100) as u8; ATTRIBUTE_COUNT];
    g
}

#[derive(Clone, Copy)]
enum Policy {
    AlwaysAttack,
    /// Defend while the hit points are below this many percent, else attack.
    DefendBelow(u16),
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
    let mut rng = XorShift32::new(seed);
    let mut s = Stats { min_turns: u32::MAX, ..Stats::default() };
    for _ in 0..FIGHTS {
        let mut b = Battle::new(game, enemy);
        while !b.is_over() {
            let action = match policy {
                Policy::AlwaysAttack => BattleAction::Attack,
                Policy::DefendBelow(p) if b.player_hp() * 100 < b.player_max_hp() * p => BattleAction::Defend,
                Policy::DefendBelow(_) => BattleAction::Attack,
            };
            b.turn(action, &mut rng);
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

const POTENTIALS: [u8; 3] = [8, 20, 31];
const LEVELS: [u8; 3] = [1, 5, 10];

/// Every kind that appears on `player level + delta`, against a player of each level 1 to 10
/// (the enemy level is cut to 1..=10), as `(player level, enemy kind, stats)`.
fn cells(potential: u8, training_percent: u32, delta: i8, policy: Policy) -> Vec<(u8, EnemyKind, Stats)> {
    let mut out = Vec::new();
    for level in 1..=ENEMY_MAX_LEVEL {
        let enemy_level = level as i8 + delta;
        if !(1..=ENEMY_MAX_LEVEL as i8).contains(&enemy_level) {
            continue;
        }
        let enemy_level = enemy_level as u8;
        let g = player(level, potential, training_percent);
        for (i, kind) in EnemyKind::ALL.iter().enumerate() {
            if kind.appears_on(enemy_level) {
                let seed = 100 + u32::from(level) * 10 + i as u32;
                out.push((level, *kind, simulate(&g, Enemy::new(*kind, enemy_level), policy, seed)));
            }
        }
    }
    out
}

fn mean_win(cells: &[(u8, EnemyKind, Stats)], only: impl Fn(EnemyKind) -> bool) -> f64 {
    let rates: Vec<f64> = cells.iter().filter(|c| only(c.1)).map(|c| c.2.win_rate()).collect();
    rates.iter().sum::<f64>() / rates.len() as f64
}

fn not_kobold(k: EnemyKind) -> bool {
    k != EnemyKind::Kobold
}

// The grain of the numbers decides what can be asked of the win rates. An attribute is an
// integer of 11 to 23 on these levels and one point is 5 to 9 percent; damage taken and given
// and the hit points all go with strength over stamina, so a fighter is worth about strength
// times stamina squared, and one point of stamina is 10 to 20 percent of the power. The dice
// are narrow (a spread of 217 to 255 over 255 and a critical hit one time in 16) and a fight
// takes three to five turns, so the win rate is a steep step function of the power: one stat
// point moves a case from 20 to 80 percent. The potential adds to that, since an untrained
// level 5 murloc of potential 20 has one point more on every attribute than the potential 16 of
// an enemy, and at level 7 to 9 none. So a band is asked of the mean over all cases (the levels
// 1 to 10 with every kind that appears on them) and a wide one of every single case.

#[test]
fn an_untrained_murloc_of_average_potential_wins_about_half_to_three_quarters_at_equal_level() {
    let c = cells(20, 0, 0, Policy::AlwaysAttack);
    assert!(c.len() >= 30, "{}", c.len());
    // the potential 20 is the average roll (8 + 0..=23, so 19.5); the enemy has 16
    let m = mean_win(&c, not_kobold);
    assert!((45.0..=75.0).contains(&m), "boar, wolf, crab and spider: {m}");
    // the kobold is the weak one
    let k = mean_win(&c, |k| k == EnemyKind::Kobold);
    assert!((70.0..=95.0).contains(&k), "kobold: {k}");
    assert!(k > m);
    for (level, kind, s) in &c {
        let w = s.win_rate();
        assert!((10.0..=95.0).contains(&w), "{kind:?} on level {level}: {w}");
    }
}

#[test]
fn the_potential_decides_between_weak_and_strong_at_equal_level() {
    let (lo, mid, hi) = (cells(8, 0, 0, Policy::AlwaysAttack), cells(20, 0, 0, Policy::AlwaysAttack), cells(31, 0, 0, Policy::AlwaysAttack));
    let all = |_| true;
    let (a, b, c) = (mean_win(&lo, all), mean_win(&mid, all), mean_win(&hi, all));
    assert!(a + 10.0 < b && b + 3.0 < c, "{a} {b} {c}");
    assert!(a >= 25.0, "even the lowest potential wins some fights: {a}");
    assert!(c >= 65.0, "the highest potential wins most fights: {c}");
}

#[test]
fn training_makes_a_murloc_clearly_stronger() {
    let none = mean_win(&cells(20, 0, 0, Policy::AlwaysAttack), |_| true);
    let quarter = mean_win(&cells(20, 25, 0, Policy::AlwaysAttack), |_| true);
    let half = mean_win(&cells(20, 50, 0, Policy::AlwaysAttack), |_| true);
    let full = mean_win(&cells(20, 100, 0, Policy::AlwaysAttack), |_| true);
    assert!(none + 20.0 < quarter, "{none} {quarter}");
    assert!(half >= 99.0 && full >= 99.0, "{half} {full}");
    // training is worth many more points than the level adds to the enemy, so the enemies of
    // the first version (no training, potential 16) are no danger to a trained murloc
}

#[test]
fn an_enemy_three_levels_higher_is_clearly_too_strong() {
    for potential in POTENTIALS {
        let c = cells(potential, 0, 3, Policy::AlwaysAttack);
        let m = mean_win(&c, |_| true);
        assert!(m <= 5.0, "potential {potential}: {m}");
        for (level, kind, s) in &c {
            assert!(s.win_rate() <= 15.0, "{kind:?} against level {level}: {}", s.win_rate());
        }
    }
}

#[test]
fn one_level_up_or_down_moves_the_win_rate_clearly() {
    let down = mean_win(&cells(20, 0, -1, Policy::AlwaysAttack), |_| true);
    let equal = mean_win(&cells(20, 0, 0, Policy::AlwaysAttack), |_| true);
    let up = mean_win(&cells(20, 0, 1, Policy::AlwaysAttack), |_| true);
    assert!(down > equal + 10.0 && equal > up + 20.0, "{down} {equal} {up}");
}

#[test]
fn fights_without_training_take_a_plausible_number_of_turns() {
    // an untrained fight is a few turns: the damage is a fifth to a third of the hit points of
    // the enemy (the shortest ones are the fast hard hitting spider and a lucky strong murloc)
    for potential in POTENTIALS {
        for (level, kind, s) in cells(potential, 0, 0, Policy::AlwaysAttack) {
            let avg = s.avg_turns();
            assert!((2.5..=8.0).contains(&avg), "{kind:?} on level {level}, potential {potential}: {avg}");
            assert!(s.max_turns <= 15, "{kind:?} on level {level}: {}", s.max_turns);
            assert!(s.min_turns >= 1);
        }
    }
}

#[test]
fn defending_does_not_win_more_fights_and_does_not_stall_them() {
    let attack = cells(20, 0, 0, Policy::AlwaysAttack);
    let careful = cells(20, 0, 0, Policy::DefendBelow(40));
    let (a, d) = (mean_win(&attack, |_| true), mean_win(&careful, |_| true));
    // giving up a strike to halve one hit is a bad trade: it loses fights, the 40 percent rule
    // loses clearly (see the document), but the fight still ends
    assert!(d <= a + 1.0, "{a} {d}");
    for (level, kind, s) in &careful {
        assert!(s.max_turns <= 40, "{kind:?} on level {level}: {}", s.max_turns);
    }
}

#[test]
fn the_pool_gives_a_murloc_of_average_potential_a_fair_fight() {
    // what the screen will do: pick an enemy for the level (one lower, equal or one higher)
    let mut rng = XorShift32::new(2026);
    let (mut wins, mut fights) = (0u32, 0u32);
    for level in 1..=ENEMY_MAX_LEVEL {
        let g = player(level, 20, 0);
        for _ in 0..1500 {
            let mut b = Battle::new(&g, Enemy::pick(level, &mut rng));
            while !b.is_over() {
                b.turn(BattleAction::Attack, &mut rng);
            }
            fights += 1;
            wins += u32::from(b.outcome() == Some(BattleOutcome::Victory));
        }
    }
    let rate = 100.0 * f64::from(wins) / f64::from(fights);
    assert!((40.0..=75.0).contains(&rate), "{rate}");
}

/// Prints the tables for the document: `cargo test -p murlocgotchi-core balance_table -- --nocapture`.
#[test]
fn balance_table() {
    let cell = |g: &Game, kind: EnemyKind, level: u8, seed: u32| {
        if !kind.appears_on(level) {
            return format!(" {:>6}     -      |", kind.name());
        }
        let s = simulate(g, Enemy::new(kind, level), Policy::AlwaysAttack, seed);
        format!(" {:>6} {:5.1}% {:4.1}t |", kind.name(), s.win_rate(), s.avg_turns())
    };
    println!("== equal level, no training");
    for level in LEVELS {
        for potential in POTENTIALS {
            let g = player(level, potential, 0);
            let row: String = EnemyKind::ALL.iter().map(|k| cell(&g, *k, level, 1000 + u32::from(level))).collect();
            println!("L{level:<2} P{potential:<2} T0   |{row}");
        }
    }
    println!("== equal level, potential 20, trained");
    for level in LEVELS {
        for training in [25, 50, 100] {
            let g = player(level, 20, training);
            let row: String = EnemyKind::ALL.iter().map(|k| cell(&g, *k, level, 2000 + u32::from(level))).collect();
            println!("L{level:<2} P20 T{training:<3} |{row}");
        }
    }
    println!("== three levels higher, no training");
    for level in [1u8, 4, 7] {
        for potential in POTENTIALS {
            let g = player(level, potential, 0);
            let row: String = EnemyKind::ALL.iter().map(|k| cell(&g, *k, level + 3, 3000)).collect();
            println!("L{level:<2} P{potential:<2} T0 +3|{row}");
        }
    }
    println!("== one level lower / one higher, potential 20, no training");
    for level in [2u8, 5, 9] {
        let g = player(level, 20, 0);
        let lo: String = EnemyKind::ALL.iter().map(|k| cell(&g, *k, level - 1, 4000)).collect();
        let hi: String = EnemyKind::ALL.iter().map(|k| cell(&g, *k, level + 1, 4000)).collect();
        println!("L{level:<2} -1 |{lo}
L{level:<2} +1 |{hi}");
    }
    println!("== always attack -> defend below 40 percent");
    for level in LEVELS {
        let g = player(level, 20, 0);
        print!("L{level:<2} P20 T0 |");
        for kind in EnemyKind::ALL {
            let a = simulate(&g, Enemy::new(kind, level), Policy::AlwaysAttack, 5);
            let d = simulate(&g, Enemy::new(kind, level), Policy::DefendBelow(40), 5);
            print!(" {:>6} {:5.1}% -> {:5.1}% |", kind.name(), a.win_rate(), d.win_rate());
        }
        println!();
    }
    println!("== means over the levels 1 to 10 and every kind that appears (win percent)");
    let all = |_| true;
    for (label, potential, training, delta) in [
        ("equal, P8 T0", 8, 0, 0),
        ("equal, P20 T0", 20, 0, 0),
        ("equal, P31 T0", 31, 0, 0),
        ("equal, P20 T25", 20, 25, 0),
        ("equal, P20 T50", 20, 50, 0),
        ("equal, P20 T100", 20, 100, 0),
        ("-1 level, P20 T0", 20, 0, -1),
        ("+1 level, P20 T0", 20, 0, 1),
        ("+3 levels, P20 T0", 20, 0, 3),
    ] {
        let c = cells(potential, training, delta, Policy::AlwaysAttack);
        let turns: f64 = c.iter().map(|x| x.2.avg_turns()).sum::<f64>() / c.len() as f64;
        let longest = c.iter().map(|x| x.2.max_turns).max().unwrap_or(0);
        println!("{label:<18} {:5.1}  (without kobold {:5.1}, kobold {:5.1}; {:.1} turns, longest {longest}; {} cases)", mean_win(&c, all), mean_win(&c, not_kobold), mean_win(&c, |k| k == EnemyKind::Kobold), turns, c.len());
    }
    println!("== per kind, equal level, P20 T0: win percent per level");
    let c = cells(20, 0, 0, Policy::AlwaysAttack);
    for kind in EnemyKind::ALL {
        let row: Vec<String> = c.iter().filter(|x| x.1 == kind).map(|x| format!("L{}:{:.0}", x.0, x.2.win_rate())).collect();
        println!("{:>6} {}", kind.name(), row.join(" "));
    }
}

/// Search helper (not part of the suite): tries profiles per kind and prints the best ones.
#[test]
#[ignore]
fn tune_profiles() {
    // (kind, strength range, agility, stamina range, target win percent for P20 without training)
    type Shape = (EnemyKind, (u16, u16), (u16, u16), (u16, u16), f64);
    let shapes: [Shape; 5] = [
        (EnemyKind::Boar, (85, 115), (85, 95), (100, 125), 55.0),
        (EnemyKind::Wolf, (90, 130), (115, 135), (80, 115), 55.0),
        (EnemyKind::Kobold, (85, 105), (100, 110), (85, 105), 80.0),
        (EnemyKind::Crab, (60, 100), (70, 90), (110, 150), 55.0),
        (EnemyKind::Spider, (110, 160), (120, 135), (65, 100), 55.0),
    ];
    for (kind, (s0, s1), (a0, _), (t0, t1), target) in shapes {
        let (lo, hi) = kind.level_range();
        let mut best: Vec<(f64, u16, u16, u16, Vec<i32>)> = Vec::new();
        for s in (s0..=s1).step_by(2) {
            for agi in [a0] {
                for t in (t0..=t1).step_by(2) {
                    let mut sum = 0.0f64;
                    let mut rates = Vec::new();
                    for level in lo..=hi {
                        let g = player(level, 20, 0);
                        let e = Enemy::with_profile(kind, level, [s, agi, t, 100, 100]);
                        let w = simulate(&g, e, Policy::AlwaysAttack, 9).win_rate();
                        sum += (w - target) * (w - target);
                        rates.push(w as i32);
                    }
                    best.push((sum / f64::from(hi - lo + 1), s, agi, t, rates));
                }
            }
        }
        best.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        for b in &best[..3] {
            println!("{:?}: rms2 {:.0} s{} a{} t{} {:?}", kind, b.0, b.1, b.2, b.3, b.4);
        }
    }
}
