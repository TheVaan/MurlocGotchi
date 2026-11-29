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
    // level 10, attack 22 against defense 22: (2*10/5 + 2) * 40 * 22 / 22 / 50 + 2 = 6
    let (d, crit) = damage(10, 22, 22, false, &mut Script::new(&[NO_CRIT, 38]));
    assert_eq!((d, crit), (6, false), "the best spread roll (38) is 255 / 255");
    let (d, _) = damage(10, 22, 22, false, &mut Script::new(&[NO_CRIT, 0]));
    assert_eq!(d, 5, "6 * 217 / 255 rounded down");
    // twice the attack: 240 * 44 / 22 / 50 + 2 = 11
    let (d, _) = damage(10, 44, 22, false, &mut Script::new(&[NO_CRIT, 38]));
    assert_eq!(d, 11);
    // a critical hit doubles the 6 before the spread: 12 * 217 / 255
    let (d, crit) = damage(10, 22, 22, false, &mut Script::new(&[CRIT, 0]));
    assert_eq!((d, crit), (10, true));
    // level 1 has the factor (0 + 2): 80 * 11 / 11 / 50 + 2 = 3
    let (d, _) = damage(1, 11, 11, false, &mut Script::new(&[NO_CRIT, 38]));
    assert_eq!(d, 3);
    let (d, _) = damage(1, 11, 11, false, &mut Script::new(&[NO_CRIT, 0]));
    assert_eq!(d, 2, "3 * 217 / 255");
}

#[test]
fn a_defended_hit_does_half_and_a_hit_is_never_less_than_1() {
    let (d, _) = damage(10, 22, 22, false, &mut Script::new(&[NO_CRIT, 38]));
    let (dd, _) = damage(10, 22, 22, true, &mut Script::new(&[NO_CRIT, 38]));
    assert_eq!((d, dd), (6, 3));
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
    let g = murloc(10, 20, 0); // all 22, hit points 22
    let enemy = Enemy::new(EnemyKind::Boar, 10); // plain 21: strength 21, agility 17, stamina 23
    let mut b = Battle::new(&g, enemy);
    assert_eq!((b.player_hp(), b.player_max_hp()), (22, 22));
    assert_eq!((b.enemy_hp(), b.enemy_max_hp()), (23, 23));
    assert_eq!(b.enemy_name(), "Boar");
    // the player is faster (22 against 17): no coin
    let r = b.turn(BattleAction::Attack, &mut Script::new(&[NO_CRIT, 38, NO_CRIT, 38]));
    let p = r.strike_of(Side::Player).unwrap();
    let e = r.strike_of(Side::Enemy).unwrap();
    // player: 240 * 22 / 23 / 50 + 2 = 6; enemy: 240 * 21 / 22 / 50 + 2 = 6 (the best spread, so 6)
    assert_eq!((p.damage, p.critical, p.defended), (6, false, false));
    assert_eq!((e.damage, e.critical, e.defended), (6, false, false));
    assert_eq!((r.player_hp, r.enemy_hp), (16, 17));
    assert_eq!((b.player_hp(), b.enemy_hp(), b.turns()), (16, 17, 1));
    assert!(!r.is_over() && !b.is_over());
}

#[test]
fn defending_gives_up_the_strike_and_halves_the_damage() {
    let g = murloc(10, 20, 0);
    let mut b = Battle::new(&g, Enemy::new(EnemyKind::Boar, 10));
    let r = b.turn(BattleAction::Defend, &mut Script::new(&[NO_CRIT, 38]));
    assert!(r.strike_of(Side::Player).is_none(), "defending is not striking");
    let e = r.strike_of(Side::Enemy).unwrap();
    assert!(e.defended);
    assert_eq!(e.damage, 3, "6 halved");
    assert_eq!((r.player_hp, r.enemy_hp), (19, 23));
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
fn only_defending_does_not_stall_the_fight_it_is_lost_slowly() {
    // a hit is never less than 1, so even halved damage wears the player down
    let g = murloc(10, 31, 100);
    let mut b = Battle::new(&g, Enemy::new(EnemyKind::Spider, 10));
    let mut rng = crate::rng::XorShift32::new(3);
    let mut turns = 0;
    while !b.is_over() {
        let r = b.turn(BattleAction::Defend, &mut rng);
        assert!(r.strike_of(Side::Enemy).unwrap().damage >= 1);
        turns += 1;
        assert!(turns < 1000);
    }
    assert_eq!(b.outcome(), Some(BattleOutcome::Defeat));
    assert_eq!(b.enemy_hp(), b.enemy_max_hp(), "a defender never hurts the enemy");
}
