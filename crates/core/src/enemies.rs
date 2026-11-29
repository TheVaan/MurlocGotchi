//! The enemies of the first fights: five kinds on levels 1 to 10
//! (`docs/planung/10-spielwerte-phase-2.md`, sections 6 and "Kampf: Umsetzung und Messwerte").
//!
//! An enemy has the same attribute formula as the player ([`attributes::value`]) with potential
//! 16 in every attribute and no training (TP "easy" trainers); its **profile** then scales each
//! attribute in percent, so a boar is tough and a spider fast and fragile. The profiles are our
//! own numbers. Hit points are the value of stamina, as for the player.
use crate::attributes::{self, Attribute};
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

    /// The levels this kind appears on, both ends included. Together the kinds cover 1 to 10.
    pub const fn level_range(self) -> (u8, u8) {
        match self {
            EnemyKind::Boar => (1, 7),
            EnemyKind::Wolf => (3, 10),
            EnemyKind::Kobold => (1, 5),
            EnemyKind::Crab => (2, 8),
            EnemyKind::Spider => (5, 10),
        }
    }

    /// Percent of the plain attribute value, in the order of [`Attribute::ALL`]
    /// (strength, agility, stamina, intellect, spirit). Intellect and spirit do nothing in a
    /// fight yet and stay at 100.
    ///
    /// Balanced by the win rate, not by a sum of percents: the damage taken and given grows with
    /// strength over stamina, and the hit points are the stamina as well, so the strength of a
    /// fighter is about strength times stamina squared. The numbers come from the search in
    /// `battle/balance.rs` (`tune_profiles`): an untrained murloc of potential 20 wins about half
    /// to three quarters of the fights at equal level.
    pub const fn profile(self) -> [u16; ATTRIBUTE_COUNT] {
        match self {
            // tough: stamina up, strength down, slow
            EnemyKind::Boar => [100, 85, 110, 100, 100],
            // fast, hits well, a little fragile
            EnemyKind::Wolf => [110, 115, 88, 100, 100],
            // the weak one: plain strength and agility, little stamina; with the boar it is the
            // common one on the low levels (the "numerous" one)
            EnemyKind::Kobold => [100, 100, 88, 100, 100],
            // slow and hard to wear down, hits feebly
            EnemyKind::Crab => [90, 70, 120, 100, 100],
            // fast and hits hardest, but has the least stamina
            EnemyKind::Spider => [140, 120, 81, 100, 100],
        }
    }

    /// Whether this kind appears on `level`.
    pub fn appears_on(self, level: u8) -> bool {
        let (lo, hi) = self.level_range();
        (lo..=hi).contains(&level)
    }
}

/// One enemy: its kind, level and the five attribute values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Enemy {
    pub kind: EnemyKind,
    pub level: u8,
    values: [u16; ATTRIBUTE_COUNT],
}

impl Enemy {
    /// An enemy of `kind`; `level` is clamped to `1..=ENEMY_MAX_LEVEL` (not to the range of the
    /// kind, so the tests and the balancing can ask for any combination).
    pub fn new(kind: EnemyKind, level: u8) -> Self {
        Self::with_profile(kind, level, kind.profile())
    }

    /// Like [`Enemy::new`] with another profile (the balancing tests try profiles out).
    pub(crate) fn with_profile(kind: EnemyKind, level: u8, profile: [u16; ATTRIBUTE_COUNT]) -> Self {
        let level = level.clamp(1, ENEMY_MAX_LEVEL);
        let plain = attributes::value(ENEMY_POTENTIAL, level, 0, 0);
        let mut values = [0u16; ATTRIBUTE_COUNT];
        for (v, pct) in values.iter_mut().zip(profile) {
            *v = (plain * pct / 100).max(1);
        }
        Self { kind, level, values }
    }

    /// An enemy for a player of `player_level`: the level is the player's, one lower, or one
    /// higher (clamped to `1..=ENEMY_MAX_LEVEL`), the kind is one of those that appear on it.
    pub fn pick<R: Rng + ?Sized>(player_level: u8, rng: &mut R) -> Self {
        let offset = rng.below(3) as i16 - 1;
        let level = (i16::from(player_level) + offset).clamp(1, i16::from(ENEMY_MAX_LEVEL)) as u8;
        let count = EnemyKind::ALL.iter().filter(|k| k.appears_on(level)).count() as u32;
        let nth = rng.below(count.max(1)) as usize;
        let kind = EnemyKind::ALL.iter().copied().filter(|k| k.appears_on(level)).nth(nth).unwrap_or(EnemyKind::Boar);
        Self::new(kind, level)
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

    #[test]
    fn an_enemy_follows_the_attribute_formula_with_potential_16_and_no_training() {
        // level 10: 10 + 10 + 16 * 10 / 100 = 21 plain
        let wolf = Enemy::new(EnemyKind::Wolf, 10);
        assert_eq!(wolf.attribute_value(Attribute::Strength), 23, "110 percent of 21, rounded down");
        assert_eq!(wolf.attribute_value(Attribute::Agility), 24);
        assert_eq!(wolf.attribute_value(Attribute::Stamina), 18);
        assert_eq!(wolf.attribute_value(Attribute::Intellect), 21);
        assert_eq!(wolf.max_hp(), 18, "the hit points are the stamina");
        // level 1: 10 + 1 + 0 = 11 plain
        assert_eq!(Enemy::new(EnemyKind::Boar, 1).max_hp(), 12);
    }

    #[test]
    fn the_level_is_clamped_to_1_to_10() {
        assert_eq!(Enemy::new(EnemyKind::Crab, 0).level, 1);
        assert_eq!(Enemy::new(EnemyKind::Crab, 200).level, 10);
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
    fn the_kinds_cover_every_level_from_1_to_10() {
        for level in 1..=ENEMY_MAX_LEVEL {
            assert!(EnemyKind::ALL.iter().any(|k| k.appears_on(level)), "level {level}");
        }
        for kind in EnemyKind::ALL {
            let (lo, hi) = kind.level_range();
            assert!(1 <= lo && lo <= hi && hi <= ENEMY_MAX_LEVEL, "{kind:?}");
        }
    }

    #[test]
    fn the_pick_stays_near_the_player_and_inside_the_range_of_the_kind() {
        // scripted: offset roll 0 = one lower, 1 = same, 2 = one higher
        let e = Enemy::pick(5, &mut Fixed(0));
        assert_eq!(e.level, 4);
        assert!(e.kind.appears_on(4));
        assert_eq!(Enemy::pick(5, &mut Fixed(1)).level, 5);
        assert_eq!(Enemy::pick(5, &mut Fixed(2)).level, 6);
        // clamped at both ends
        assert_eq!(Enemy::pick(1, &mut Fixed(0)).level, 1);
        assert_eq!(Enemy::pick(10, &mut Fixed(2)).level, 10);
        assert_eq!(Enemy::pick(80, &mut Fixed(1)).level, 10, "a high player meets level 10");
        // the kind roll picks among those that appear: level 1 has boar and kobold
        // (the same scripted roll 1 gives the level 1 and then the second of the two: the kobold)
        assert_eq!(Enemy::pick(1, &mut Fixed(1)).kind, EnemyKind::Kobold);
        assert_eq!(Enemy::pick(1, &mut Fixed(0)).kind, EnemyKind::Boar);
    }

    #[test]
    fn the_pick_meets_every_kind_over_many_rolls_and_never_leaves_its_range() {
        let mut rng = XorShift32::new(99);
        let mut seen = [false; 5];
        for _ in 0..2000 {
            let player = 1 + rng.below(12) as u8;
            let e = Enemy::pick(player, &mut rng);
            assert!(e.kind.appears_on(e.level));
            assert!(e.level.abs_diff(player.min(ENEMY_MAX_LEVEL)) <= 1, "{player} {}", e.level);
            seen[EnemyKind::ALL.iter().position(|k| *k == e.kind).unwrap()] = true;
        }
        assert!(seen.iter().all(|s| *s));
    }
}
