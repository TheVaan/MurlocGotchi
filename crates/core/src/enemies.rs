//! The enemies of the fights: five kinds on the levels 1 to 100
//! (`docs/planung/10-spielwerte-phase-2.md`, sections 6; `docs/planung/11-kampf-balance.md`).
//!
//! An enemy has the same attribute formula as the player ([`attributes::value`]) with potential
//! 16 in every attribute and a **training** that grows with its level (the training of a murloc
//! that plays at the usual pace, see [`enemy_training`]). The plain value then **follows the
//! murloc** (see [`Enemy::for_game`]) and the **profile** of the kind scales each attribute in
//! percent, so a boar is tough and a spider fast and fragile. One enemy in six is a champion with
//! a little more of everything and twice the experience. The profiles are our own numbers. Hit
//! points are the value of stamina, as for the player.
use crate::attributes::{self, Attribute};
use crate::game::Game;
use crate::rng::Rng;
use crate::values::*;

/// The creature types of the first version. The names are plain English words, no game names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnemyKind {
    Boar,
    Wolf,
    Kobold,
    Crab,
    Spider,
}

impl EnemyKind {
    pub const ALL: [EnemyKind; 5] = [EnemyKind::Boar, EnemyKind::Wolf, EnemyKind::Kobold, EnemyKind::Crab, EnemyKind::Spider];

    /// A neutral English name for the screen.
    pub const fn name(self) -> &'static str {
        match self {
            EnemyKind::Boar => "Boar",
            EnemyKind::Wolf => "Wolf",
            EnemyKind::Kobold => "Kobold",
            EnemyKind::Crab => "Crab",
            EnemyKind::Spider => "Spider",
        }
    }

    /// The levels this kind appears on, both ends included. Together the kinds cover 1 to 100;
    /// the kobold, the weak one, only lives on the lower half.
    pub const fn level_range(self) -> (u8, u8) {
        match self {
            EnemyKind::Boar => (1, ENEMY_MAX_LEVEL),
            EnemyKind::Wolf => (3, ENEMY_MAX_LEVEL),
            EnemyKind::Kobold => (1, KOBOLD_MAX_LEVEL),
            EnemyKind::Crab => (2, ENEMY_MAX_LEVEL),
            EnemyKind::Spider => (5, ENEMY_MAX_LEVEL),
        }
    }

    /// Percent of the plain attribute value, in the order of [`Attribute::ALL`]
    /// (strength, agility, stamina, intellect, spirit). Intellect and spirit do nothing in a
    /// fight yet and stay at 100.
    ///
    /// Balanced by the win rate, not by a sum of percents: the damage taken and given grows with
    /// strength over stamina, and the hit points are the stamina as well, so the strength of a
    /// fighter is about strength times stamina squared (`s * st * st` in percent, 100 = plain).
    /// The numbers come from the search in `battle/balance.rs` (`tune_profiles`): a murloc that
    /// plays at the usual pace wins about 87 percent against the kobold, 62 against the boar, 60
    /// against the wolf, 59 against the crab and 54 against the spider; the agility follows the
    /// character (fast above 100, slow below) and only decides who strikes first.
    pub const fn profile(self) -> [u16; ATTRIBUTE_COUNT] {
        match self {
            // tough: stamina up, strength down, slow
            EnemyKind::Boar => [100, 85, 104, 100, 100],
            // fast, hits well, a little fragile
            EnemyKind::Wolf => [102, 115, 94, 100, 100],
            // the weak one: plain strength and agility, little stamina; with the boar it is the
            // common one on the low levels (the "numerous" one)
            EnemyKind::Kobold => [104, 100, 94, 100, 100],
            // slow and hard to wear down, hits feebly
            EnemyKind::Crab => [98, 70, 106, 100, 100],
            // fast and hits hardest, but has the least stamina
            EnemyKind::Spider => [126, 122, 84, 100, 100],
        }
    }

    /// Whether this kind appears on `level`.
    pub fn appears_on(self, level: u8) -> bool {
        let (lo, hi) = self.level_range();
        (lo..=hi).contains(&level)
    }
}

/// The training points an enemy of `level` has in every attribute: a murloc that was trained at
/// the usual pace for its level (see `docs/planung/11-kampf-balance.md`). Grows by
/// [`ENEMY_TRAINING_TENTHS_PER_LEVEL`] tenths of a point per level up to [`ENEMY_TRAINING_MAX`].
pub fn enemy_training(level: u8) -> u8 {
    let t = u32::from(level.saturating_sub(1)) * ENEMY_TRAINING_TENTHS_PER_LEVEL / 10;
    t.min(u32::from(ENEMY_TRAINING_MAX)) as u8
}

/// One enemy: its kind, level and the five attribute values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Enemy {
    pub kind: EnemyKind,
    pub level: u8,
    /// A champion: stronger ([`CHAMPION_PERCENT`]) and worth more (see `Game::finish_fight`).
    pub champion: bool,
    values: [u16; ATTRIBUTE_COUNT],
}

impl Enemy {
    /// An enemy of `kind`; `level` is clamped to `1..=ENEMY_MAX_LEVEL` (not to the range of the
    /// kind, so the tests and the balancing can ask for any combination). It has the plain value
    /// of the curve, whoever it fights.
    pub fn new(kind: EnemyKind, level: u8) -> Self {
        Self::build(kind, level, false, kind.profile(), None)
    }

    /// The champion of `kind` on `level` (curve value, see [`Enemy::new`]).
    pub fn champion(kind: EnemyKind, level: u8) -> Self {
        Self::build(kind, level, true, kind.profile(), None)
    }

    /// An enemy that follows `game`: the plain value is the curve value of the level, moved
    /// [`ENEMY_ADAPT_PERCENT`] percent of the way to the mean of the murloc's strength, agility
    /// and stamina, but not below the untrained value of the level.
    pub fn for_game(game: &Game, kind: EnemyKind, level: u8, champion: bool) -> Self {
        // what a fight is worth is strength times stamina squared: stamina counts twice
        let mean = (u32::from(game.attribute_value(Attribute::Strength)) + 2 * u32::from(game.attribute_value(Attribute::Stamina))) / 3;
        Self::build(kind, level, champion, kind.profile(), Some(mean))
    }

    /// Like [`Enemy::for_game`] with another profile (the balancing tests try profiles out).
    #[cfg(test)]
    pub(crate) fn for_game_with_profile(game: &Game, kind: EnemyKind, level: u8, profile: [u16; ATTRIBUTE_COUNT]) -> Self {
        let mean = (u32::from(game.attribute_value(Attribute::Strength)) + 2 * u32::from(game.attribute_value(Attribute::Stamina))) / 3;
        Self::build(kind, level, false, profile, Some(mean))
    }

    fn build(kind: EnemyKind, level: u8, champion: bool, profile: [u16; ATTRIBUTE_COUNT], follow: Option<u32>) -> Self {
        let level = level.clamp(1, ENEMY_MAX_LEVEL);
        let curve = u32::from(attributes::value(ENEMY_POTENTIAL, level, enemy_training(level), 0));
        let plain = match follow {
            None => curve,
            Some(mean) => {
                let floor = u32::from(attributes::value(ENEMY_POTENTIAL, level, 0, 0));
                let moved = (curve * (100 - ENEMY_ADAPT_PERCENT) + mean * ENEMY_ADAPT_PERCENT) / 100;
                moved.max(floor)
            }
        };
        let grade = if champion { CHAMPION_PERCENT } else { 100 };
        let mut values = [0u16; ATTRIBUTE_COUNT];
        for (v, pct) in values.iter_mut().zip(profile) {
            *v = (plain * u32::from(pct) / 100 * grade / 100).max(1) as u16;
        }
        Self { kind, level, champion, values }
    }

    /// An enemy for `game`: the level is the murloc's, one lower, or one higher (clamped to
    /// `1..=ENEMY_MAX_LEVEL`), the kind is one of those that appear on it, one in
    /// [`CHAMPION_ONE_IN`] is a champion, and its strength follows the murloc's (see
    /// [`Enemy::for_game`]). Dice order: level, kind, champion.
    pub fn pick<R: Rng + ?Sized>(game: &Game, rng: &mut R) -> Self {
        let offset = rng.below(3) as i16 - 1;
        let level = (i16::from(game.level()) + offset).clamp(1, i16::from(ENEMY_MAX_LEVEL)) as u8;
        let count = EnemyKind::ALL.iter().filter(|k| k.appears_on(level)).count() as u32;
        let nth = rng.below(count.max(1)) as usize;
        let kind = EnemyKind::ALL.iter().copied().filter(|k| k.appears_on(level)).nth(nth).unwrap_or(EnemyKind::Boar);
        let champion = rng.below(CHAMPION_ONE_IN) == 0;
        Self::for_game(game, kind, level, champion)
    }

    pub fn name(&self) -> &'static str {
        self.kind.name()
    }

    pub fn attribute_value(&self, attribute: Attribute) -> u16 {
        self.values[attribute.index()]
    }

    /// Hit points: the value of stamina.
    pub fn max_hp(&self) -> u16 {
        self.attribute_value(Attribute::Stamina)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::XorShift32;

    struct Fixed(u32);
    impl Rng for Fixed {
        fn below(&mut self, n: u32) -> u32 {
            self.0.min(n - 1)
        }
    }

    fn murloc(level: u8, potential: u8, training: u8) -> Game {
        let mut g = Game::new(0, crate::game::Area::ElwynnForest);
        g.stage = crate::game::Stage::Baby;
        g.xp = (u32::from(level) - 1) * XP_PER_LEVEL;
        g.potential = [potential; ATTRIBUTE_COUNT];
        g.training = [training; ATTRIBUTE_COUNT];
        g
    }

    #[test]
    fn an_enemy_follows_the_attribute_formula_with_potential_16_and_the_training_of_the_curve() {
        // level 10: 10 + 10 + 16 * 10 / 100 + 45 (the training of the curve) = 66 plain
        let wolf = Enemy::new(EnemyKind::Wolf, 10);
        assert_eq!(wolf.attribute_value(Attribute::Strength), 67, "102 percent of 66, rounded down");
        assert_eq!(wolf.attribute_value(Attribute::Agility), 75);
        assert_eq!(wolf.attribute_value(Attribute::Stamina), 62);
        assert_eq!(wolf.attribute_value(Attribute::Intellect), 66);
        assert_eq!(wolf.max_hp(), 62, "the hit points are the stamina");
        assert!(!wolf.champion);
        // level 1: 10 + 1 + 0 + 0 = 11 plain
        assert_eq!(Enemy::new(EnemyKind::Boar, 1).max_hp(), 11);
        // level 100: 10 + 100 + 16 + 75 = 201 plain
        assert_eq!(Enemy::new(EnemyKind::Boar, 100).max_hp(), 209, "201 plain, 104 percent");
    }

    #[test]
    fn the_training_of_the_curve_grows_by_five_points_a_level_and_stops_at_75() {
        assert_eq!([1, 2, 3, 11, 16, 17, 50, 100].map(enemy_training), [0, 5, 10, 50, 75, 75, 75, 75]);
    }

    #[test]
    fn a_champion_has_three_percent_more_on_every_attribute() {
        let (normal, champion) = (Enemy::new(EnemyKind::Wolf, 10), Enemy::champion(EnemyKind::Wolf, 10));
        assert!(champion.champion);
        for a in Attribute::ALL {
            assert_eq!(champion.attribute_value(a), (u32::from(normal.attribute_value(a)) * 103 / 100) as u16, "{a:?}");
        }
        // 66 * 102 / 100 = 67, then 67 * 103 / 100 = 69
        assert_eq!(champion.attribute_value(Attribute::Strength), 69);
    }

    #[test]
    fn an_enemy_that_follows_the_murloc_moves_four_fifths_of_the_way_and_never_below_the_untrained_value() {
        // level 50: the curve is 10 + 50 + 8 + 75 = 143; a murloc with potential 20 and training 89
        // has 10 + 50 + 10 + 89 = 159 on strength and stamina: 143 + 80 percent of 16 = 155
        let g = murloc(50, 20, 89);
        let e = Enemy::for_game(&g, EnemyKind::Boar, 50, false);
        assert_eq!(e.attribute_value(Attribute::Intellect), 155);
        // a stronger murloc, a stronger enemy
        let stronger = Enemy::for_game(&murloc(50, 31, 100), EnemyKind::Boar, 50, false);
        assert!(stronger.attribute_value(Attribute::Stamina) > e.attribute_value(Attribute::Stamina));
        // an untrained murloc meets an enemy weaker than the curve: 143 * 20 / 100 + 70 * 80 / 100 = 84
        let weak = Enemy::for_game(&murloc(50, 20, 0), EnemyKind::Boar, 50, false);
        assert_eq!(weak.attribute_value(Attribute::Intellect), 84);
        // ... but never weaker than an enemy without training: a level 1 murloc against a level 60
        // enemy would only get 154 * 20 / 100 + 11 * 80 / 100 = 39, the floor is 10 + 60 + 9 = 79
        let floor = Enemy::for_game(&murloc(1, 8, 0), EnemyKind::Boar, 60, false);
        assert_eq!(floor.attribute_value(Attribute::Intellect), 79);
    }

    #[test]
    fn the_level_is_clamped_to_1_to_100() {
        assert_eq!(Enemy::new(EnemyKind::Crab, 0).level, 1);
        assert_eq!(Enemy::new(EnemyKind::Crab, 200).level, 100);
    }

    #[test]
    fn the_profiles_are_balanced_and_each_kind_stands_out() {
        for kind in EnemyKind::ALL {
            let [s, a, st, i, sp] = kind.profile();
            // strength times stamina squared (in percent, 100 = plain) stays in a narrow band
            let power = u32::from(s) * u32::from(st) * u32::from(st) / 10_000;
            assert!((70..=140).contains(&power), "{kind:?} {power}");
            assert!(a > 0);
            assert_eq!((i, sp), (100, 100));
        }
        let best = |f: fn(&[u16; 5]) -> u16| EnemyKind::ALL.iter().copied().max_by_key(|k| f(&k.profile())).unwrap();
        assert_eq!(best(|p| p[2]), EnemyKind::Crab, "the crab has the stamina");
        assert_eq!(best(|p| p[0]), EnemyKind::Spider, "the spider hits hardest");
        for kind in EnemyKind::ALL {
            let fast = matches!(kind, EnemyKind::Wolf | EnemyKind::Spider);
            assert_eq!(kind.profile()[1] > 100, fast, "only the wolf and the spider are fast: {kind:?}");
        }
        let slowest = EnemyKind::ALL.iter().copied().min_by_key(|k| k.profile()[1]).unwrap();
        assert_eq!(slowest, EnemyKind::Crab, "the crab is the slowest");
    }

    #[test]
    fn the_kinds_cover_every_level_from_1_to_100_and_the_kobold_stays_on_the_lower_half() {
        for level in 1..=ENEMY_MAX_LEVEL {
            assert!(EnemyKind::ALL.iter().any(|k| k.appears_on(level)), "level {level}");
            let count = EnemyKind::ALL.iter().filter(|k| k.appears_on(level)).count();
            assert!(count >= 2, "level {level} has {count} kinds");
        }
        for kind in EnemyKind::ALL {
            let (lo, hi) = kind.level_range();
            assert!(1 <= lo && lo <= hi && hi <= ENEMY_MAX_LEVEL, "{kind:?}");
        }
        assert!(EnemyKind::Kobold.appears_on(30) && !EnemyKind::Kobold.appears_on(31));
        assert!(EnemyKind::Spider.appears_on(100) && !EnemyKind::Spider.appears_on(4));
    }

    #[test]
    fn the_pick_stays_near_the_player_and_inside_the_range_of_the_kind() {
        // scripted dice, in this order: the level (0 = one lower, 1 = the same, 2 = one higher),
        // the kind, the champion (only a 0 is one)
        let g = murloc(5, 20, 0);
        let e = Enemy::pick(&g, &mut Fixed(0));
        assert_eq!(e.level, 4);
        assert!(e.kind.appears_on(4));
        assert!(e.champion, "a 0 on the last die");
        assert_eq!(Enemy::pick(&g, &mut Fixed(1)).level, 5);
        assert!(!Enemy::pick(&g, &mut Fixed(1)).champion);
        assert_eq!(Enemy::pick(&g, &mut Fixed(2)).level, 6);
        // clamped at both ends
        assert_eq!(Enemy::pick(&murloc(1, 20, 0), &mut Fixed(0)).level, 1);
        assert_eq!(Enemy::pick(&murloc(100, 20, 0), &mut Fixed(2)).level, 100);
        // the kind roll picks among those that appear: level 1 has boar and kobold
        assert_eq!(Enemy::pick(&murloc(1, 20, 0), &mut Fixed(1)).kind, EnemyKind::Kobold);
        assert_eq!(Enemy::pick(&murloc(1, 20, 0), &mut Fixed(0)).kind, EnemyKind::Boar);
    }

    #[test]
    fn the_pick_meets_every_kind_and_now_and_then_a_champion_and_never_leaves_its_range() {
        let mut rng = XorShift32::new(99);
        let mut seen = [false; 5];
        let (mut champions, mut picks) = (0u32, 0u32);
        for _ in 0..3000 {
            let level = 1 + rng.below(100) as u8;
            let g = murloc(level, 8 + rng.below(24) as u8, rng.below(60) as u8);
            let e = Enemy::pick(&g, &mut rng);
            assert!(e.kind.appears_on(e.level));
            assert!(e.level.abs_diff(level) <= 1, "{level} {}", e.level);
            seen[EnemyKind::ALL.iter().position(|k| *k == e.kind).unwrap()] = true;
            champions += u32::from(e.champion);
            picks += 1;
        }
        assert!(seen.iter().all(|s| *s));
        // one in six, give or take
        assert!((picks / 9..picks / 4).contains(&champions), "{champions} of {picks}");
    }
}
