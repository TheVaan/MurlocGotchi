use super::*;
use crate::enemies::EnemyKind;
use crate::game::{Area, Stage};

/// Dice that give the scripted numbers one after the other (each cut to `n - 1`), and fail when
/// the script runs out, so a test also sees how many dice a turn used.
struct Script(Vec<u32>, usize);

impl Script {
    fn new(v: &[u32]) -> Self {
        Script(v.to_vec(), 0)
    }
    fn used(&self) -> usize {
        self.1
    }
}

impl Rng for Script {
    fn below(&mut self, n: u32) -> u32 {
        let v = self.0[self.1];
        self.1 += 1;
        v.min(n - 1)
    }
}

/// A baby of `level` with `potential` everywhere and `training` points in each attribute.
fn murloc(level: u8, potential: u8, training: u8) -> Game {
    let mut g = Game::new(1_800_000_000, Area::ElwynnForest);
    g.stage = Stage::Baby;
    g.xp = (u32::from(level) - 1) * XP_PER_LEVEL;
    g.potential = [potential; ATTRIBUTE_COUNT];
    g.training = [training; ATTRIBUTE_COUNT];
    g
}

/// The two dice of a strike: "no critical hit" (any 1 to 15) and the spread roll.
const NO_CRIT: u32 = 5;
const CRIT: u32 = 0;

#[test]
fn the_damage_follows_the_formula() {
    // level 10, attack 22 against defense 22: (2*10/5 + 2) * 60 * 22 / 22 / 50 + 2 = 9
    let (d, crit) = damage(10, 22, 22, false, &mut Script::new(&[NO_CRIT, 38]));
    assert_eq!((d, crit), (9, false), "the best spread roll (38) is 255 / 255");
    let (d, _) = damage(10, 22, 22, false, &mut Script::new(&[NO_CRIT, 0]));
    assert_eq!(d, 7, "9 * 217 / 255 rounded down");
    // twice the attack: 360 * 44 / 22 / 50 + 2 = 16
    let (d, _) = damage(10, 44, 22, false, &mut Script::new(&[NO_CRIT, 38]));
    assert_eq!(d, 16);
    // a critical hit doubles the 9 before the spread: 18 * 217 / 255
    let (d, crit) = damage(10, 22, 22, false, &mut Script::new(&[CRIT, 0]));
    assert_eq!((d, crit), (15, true));
    // level 1 has the factor (0 + 2): 120 * 11 / 11 / 50 + 2 = 4
    let (d, _) = damage(1, 11, 11, false, &mut Script::new(&[NO_CRIT, 38]));
    assert_eq!(d, 4);
    let (d, _) = damage(1, 11, 11, false, &mut Script::new(&[NO_CRIT, 0]));
    assert_eq!(d, 3, "4 * 217 / 255");
    // level 100: (2*100/5 + 2) * 60 * 200 / 200 / 50 + 2 = 52
    let (d, _) = damage(100, 200, 200, false, &mut Script::new(&[NO_CRIT, 38]));
    assert_eq!(d, 52);
}

#[test]
fn a_defended_hit_does_half_and_a_hit_is_never_less_than_1() {
    let (d, _) = damage(10, 22, 22, false, &mut Script::new(&[NO_CRIT, 38]));
    let (dd, _) = damage(10, 22, 22, true, &mut Script::new(&[NO_CRIT, 38]));
    assert_eq!((d, dd), (9, 4));
    // a feeble attacker against a wall: still 1, also when defended
    let (d, _) = damage(1, 1, 1000, false, &mut Script::new(&[NO_CRIT, 0]));
    assert_eq!(d, 1);
    let (d, _) = damage(1, 1, 1000, true, &mut Script::new(&[NO_CRIT, 0]));
    assert_eq!(d, 1);
}

#[test]
fn the_faster_side_strikes_first_and_a_tie_is_a_coin_flip() {
    // player level 1, potential 16: agility 11. Kobold level 1: agility 11 (a tie)
    let g = murloc(1, 16, 0);
    let kobold = Enemy::new(EnemyKind::Kobold, 1);
    assert_eq!(kobold.attribute_value(Attribute::Agility), 11);
    // the coin: 0 = the player first, 1 = the enemy first (then two dice per strike; a spread
    // roll of 10 hurts, but the kobold with 9 hit points and the player with 11 both survive)
    let mut b = Battle::new(&g, kobold);
    let mut dice = Script::new(&[0, NO_CRIT, 10, NO_CRIT, 10]);
    let r = b.turn(BattleAction::Attack, &mut dice);
    assert_eq!(dice.used(), 5, "a coin and two strikes");
    assert_eq!(r.strikes[0].unwrap().attacker, Side::Player);
    assert_eq!(r.strikes[1].unwrap().attacker, Side::Enemy);
    let mut b = Battle::new(&g, kobold);
    let r = b.turn(BattleAction::Attack, &mut Script::new(&[1, NO_CRIT, 10, NO_CRIT, 10]));
    assert_eq!(r.strikes[0].unwrap().attacker, Side::Enemy);
    assert_eq!(r.strikes[1].unwrap().attacker, Side::Player);

    // a faster player needs no coin: wolf level 1 has agility 13, a trained player has more
    let quick = murloc(1, 16, 10);
    let mut dice = Script::new(&[NO_CRIT, 10, NO_CRIT, 10]);
    let r = Battle::new(&quick, Enemy::new(EnemyKind::Wolf, 1)).turn(BattleAction::Attack, &mut dice);
    assert_eq!(dice.used(), 4, "no coin");
    assert_eq!(r.strikes[0].unwrap().attacker, Side::Player);
    // a slower player is second, without a coin as well
    let mut dice = Script::new(&[NO_CRIT, 10, NO_CRIT, 10]);
    let r = Battle::new(&g, Enemy::new(EnemyKind::Wolf, 1)).turn(BattleAction::Attack, &mut dice);
    assert_eq!(dice.used(), 4);
    assert_eq!(r.strikes[0].unwrap().attacker, Side::Enemy);
}

#[test]
fn an_attack_turn_reports_both_strikes_and_the_hit_points() {
    let g = murloc(10, 20, 45); // all 67 (10 + 10 + 2 + 45), hit points 67
    let enemy = Enemy::new(EnemyKind::Boar, 10); // plain 66: strength 66, agility 56, stamina 68
    let mut b = Battle::new(&g, enemy);
    assert_eq!((b.player_hp(), b.player_max_hp()), (67, 67));
    assert_eq!((b.enemy_hp(), b.enemy_max_hp()), (68, 68));
    assert_eq!(b.enemy_name(), "Boar");
    assert!(b.guard_ready());
    // the player is faster (67 against 56): no coin
    let r = b.turn(BattleAction::Attack, &mut Script::new(&[NO_CRIT, 38, NO_CRIT, 38]));
    let p = r.strike_of(Side::Player).unwrap();
    let e = r.strike_of(Side::Enemy).unwrap();
    // player: 360 * 67 / 68 / 50 + 2 = 9; enemy: 360 * 66 / 67 / 50 + 2 = 9 (the best spread)
    assert_eq!((p.damage, p.critical, p.defended, p.counter), (9, false, false, false));
    assert_eq!((e.damage, e.critical, e.defended, e.counter), (9, false, false, false));
    assert_eq!((r.player_hp, r.enemy_hp), (58, 59));
    assert_eq!((b.player_hp(), b.enemy_hp(), b.turns()), (58, 59, 1));
    assert!(!r.is_over() && !b.is_over());
}

/// The murloc and the boar of the test above: 67 and 68 hit points, both strike for 9 with the
/// best spread.
fn guard_fixture() -> Battle {
    Battle::new(&murloc(10, 20, 45), Enemy::new(EnemyKind::Boar, 10))
}

#[test]
fn a_ready_guard_halves_the_blow_and_strikes_back_with_60_percent() {
    let mut b = guard_fixture();
    // the enemy strikes first into the guard, then the murloc counters: two strikes, four dice
    let mut dice = Script::new(&[NO_CRIT, 38, NO_CRIT, 38]);
    let r = b.turn(BattleAction::Defend, &mut dice);
    assert_eq!(dice.used(), 4, "no coin: the guard needs no order");
    let e = r.strikes[0].unwrap();
    let p = r.strikes[1].unwrap();
    assert_eq!((e.attacker, e.defended, e.counter, e.damage), (Side::Enemy, true, false, 4), "9 halved");
    assert_eq!((p.attacker, p.defended, p.counter, p.damage), (Side::Player, false, true, 5), "60 percent of 9, rounded down");
    assert_eq!((r.player_hp, r.enemy_hp), (63, 63));
    assert!(!b.guard_ready(), "the guard has to wait");
}

#[test]
fn the_guard_waits_two_turns_and_is_ready_again_after_two_blows() {
    let mut b = guard_fixture();
    let strike = || Script::new(&[NO_CRIT, 38, NO_CRIT, 38]);
    b.turn(BattleAction::Defend, &mut strike());
    assert!(!b.guard_ready());
    b.turn(BattleAction::Attack, &mut strike());
    assert!(!b.guard_ready(), "one turn later it is still waiting");
    b.turn(BattleAction::Attack, &mut strike());
    assert!(b.guard_ready(), "after two turns it is ready");
    let r = b.turn(BattleAction::Defend, &mut strike());
    assert!(r.strikes[1].unwrap().counter);
}

#[test]
fn a_guard_that_is_still_waiting_only_halves_the_blow_and_gives_up_the_strike() {
    let mut b = guard_fixture();
    b.turn(BattleAction::Defend, &mut Script::new(&[NO_CRIT, 38, NO_CRIT, 38]));
    let mut dice = Script::new(&[NO_CRIT, 38]);
    let r = b.turn(BattleAction::Defend, &mut dice);
    assert_eq!(dice.used(), 2, "one blow, the enemy's");
    assert!(r.strike_of(Side::Player).is_none(), "no counter");
    let e = r.strike_of(Side::Enemy).unwrap();
    assert!(e.defended);
    assert_eq!(e.damage, 4);
    // the turn counted down the wait: one more waiting turn and the guard is ready again
    assert!(!b.guard_ready());
    b.turn(BattleAction::Defend, &mut Script::new(&[NO_CRIT, 38]));
    assert!(b.guard_ready(), "waiting turns count too");
}

#[test]
fn a_guard_does_not_strike_back_when_the_blow_defeats_the_murloc() {
    // a level 1 murloc against a level 10 spider that kills it with one critical hit, guarded or not
    let g = murloc(1, 16, 0);
    let mut b = Battle::new(&g, Enemy::new(EnemyKind::Spider, 10));
    let mut dice = Script::new(&[CRIT, 38]);
    let r = b.turn(BattleAction::Defend, &mut dice);
    assert_eq!(dice.used(), 2, "no counter from the dead");
    assert_eq!(r.outcome, Some(BattleOutcome::Defeat));
    assert!(r.strikes[1].is_none());
}

#[test]
fn a_counter_can_win_the_fight() {
    let mut b = guard_fixture();
    b.enemy_hp = 3;
    let r = b.turn(BattleAction::Defend, &mut Script::new(&[NO_CRIT, 38, NO_CRIT, 38]));
    assert_eq!(r.outcome, Some(BattleOutcome::Victory));
    assert_eq!(r.enemy_hp, 0);
}

#[test]
fn fleeing_does_not_use_the_guard() {
    let mut b = guard_fixture();
    b.turn(BattleAction::Flee, &mut Script::new(&[]));
    assert!(b.guard_ready());
}

#[test]
fn fleeing_ends_the_fight_at_once_without_a_strike() {
    let g = murloc(5, 20, 0);
    let mut b = Battle::new(&g, Enemy::new(EnemyKind::Spider, 6));
    let mut dice = Script::new(&[]);
    let r = b.turn(BattleAction::Flee, &mut dice);
    assert_eq!(dice.used(), 0, "no dice, no strike");
    assert_eq!(r.strikes, [None, None]);
    assert_eq!(r.outcome, Some(BattleOutcome::Fled));
    assert!(r.is_over() && b.is_over());
    assert_eq!((r.player_hp, r.enemy_hp), (b.player_max_hp(), b.enemy_max_hp()));
}

#[test]
fn a_victory_stops_the_turn_before_the_enemy_strikes() {
    // a strongly trained level 1 murloc against a kobold: one hit is enough
    let g = murloc(1, 31, 100);
    let mut b = Battle::new(&g, Enemy::new(EnemyKind::Kobold, 1));
    let mut dice = Script::new(&[NO_CRIT, 38]);
    let r = b.turn(BattleAction::Attack, &mut dice);
    assert_eq!(dice.used(), 2, "the player is faster and the enemy is down: no strike back");
    assert_eq!(r.outcome, Some(BattleOutcome::Victory));
    assert_eq!(r.enemy_hp, 0);
    assert_eq!(r.player_hp, b.player_max_hp());
    assert!(r.strikes[1].is_none());
}

#[test]
fn a_defeat_stops_the_turn_before_the_player_strikes() {
    // a level 1 murloc against a level 10 spider: the spider is faster and one hit is enough
    let g = murloc(1, 16, 0);
    let mut b = Battle::new(&g, Enemy::new(EnemyKind::Spider, 10));
    let r = b.turn(BattleAction::Attack, &mut Script::new(&[CRIT, 38]));
    assert_eq!(r.outcome, Some(BattleOutcome::Defeat));
    assert_eq!(r.player_hp, 0);
    assert_eq!(r.strikes[0].unwrap().attacker, Side::Enemy);
    assert!(r.strikes[0].unwrap().critical);
    assert!(r.strikes[1].is_none());
    assert_eq!(r.enemy_hp, b.enemy_max_hp());
}

#[test]
fn a_finished_fight_changes_nothing_any_more() {
    let g = murloc(5, 20, 0);
    let mut b = Battle::new(&g, Enemy::new(EnemyKind::Crab, 5));
    b.turn(BattleAction::Flee, &mut Script::new(&[]));
    let mut dice = Script::new(&[]);
    let r = b.turn(BattleAction::Attack, &mut dice);
    assert_eq!(dice.used(), 0);
    assert_eq!(r.strikes, [None, None]);
    assert_eq!(r.outcome, Some(BattleOutcome::Fled));
    assert_eq!(b.turns(), 1);
    assert_eq!(b.outcome(), Some(BattleOutcome::Fled));
}

#[test]
fn the_fight_is_made_from_the_game_as_it_is_now() {
    let mut g = murloc(10, 20, 0);
    let b = Battle::new(&g, Enemy::new(EnemyKind::Wolf, 10));
    assert_eq!(b.player_max_hp(), g.max_hp());
    g.training[Attribute::Stamina.index()] = 50;
    assert_eq!(b.player_max_hp(), 22, "a fight under way does not follow later changes");
    assert_eq!(Battle::new(&g, Enemy::new(EnemyKind::Wolf, 10)).player_max_hp(), 72);
}

#[test]
fn the_same_dice_replay_the_same_fight() {
    use crate::rng::XorShift32;
    let g = murloc(5, 20, 20);
    let run = |seed| {
        let mut rng = XorShift32::new(seed);
        let mut b = Battle::new(&g, Enemy::new(EnemyKind::Crab, 5));
        while !b.is_over() {
            b.turn(BattleAction::Attack, &mut rng);
        }
        (b.turns(), b.player_hp(), b.enemy_hp(), b.outcome())
    };
    assert_eq!(run(7), run(7));
}

#[test]
fn only_defending_does_not_stall_the_fight_and_strikes_back_every_third_turn() {
    let g = murloc(10, 31, 100);
    let mut b = Battle::new(&g, Enemy::new(EnemyKind::Spider, 10));
    let mut rng = crate::rng::XorShift32::new(3);
    let mut turns = 0u32;
    while !b.is_over() {
        let r = b.turn(BattleAction::Defend, &mut rng);
        assert!(r.strike_of(Side::Enemy).unwrap().damage >= 1);
        // a counter on the first turn and then on every third one (if the murloc still stands)
        let counter = r.strike_of(Side::Player).is_some();
        assert_eq!(counter, turns % 3 == 0 && r.player_hp > 0, "turn {turns}");
        turns += 1;
        assert!(turns < 1000);
    }
    assert!(turns > 3, "a fight against a level 10 spider lasts longer than one counter");
}
