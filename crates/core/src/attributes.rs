//! The five attributes, their potential and the value formula (`docs/planung/10-spielwerte-phase-2.md`,
//! section 3). The formulas follow TamaPoke (`pet.cpp` `calcStat`, `rollIV`, `trMaxFor`); the
//! base value and the five attributes are our own.
use crate::rng::Rng;
use crate::values::*;

/// The five primary values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attribute {
    Strength,
    Agility,
    Stamina,
    Intellect,
    Spirit,
}

impl Attribute {
    pub const ALL: [Attribute; ATTRIBUTE_COUNT] = [Attribute::Strength, Attribute::Agility, Attribute::Stamina, Attribute::Intellect, Attribute::Spirit];

    /// The position in arrays (the order of [`Attribute::ALL`]).
    pub const fn index(self) -> usize {
        self as usize
    }
}

/// Roll a potential: `min(31, 8 + 0..=23 + bonus / 2)` (TP `rollIV`); never below 8.
pub fn roll_potential<R: Rng + ?Sized>(rng: &mut R, bonus: u8) -> u8 {
    let v = POTENTIAL_MIN + rng.below(POTENTIAL_SPAN) as u8 + bonus / 2;
    v.min(POTENTIAL_MAX)
}

/// The most training points an attribute can hold: `70 + 30 * potential / 31`, so 77 to 100
/// (TP `trMaxFor`).
pub fn training_cap(potential: u8) -> u8 {
    (TRAINING_CAP_BASE + TRAINING_CAP_SPAN * u32::from(potential) / u32::from(POTENTIAL_MAX)) as u8
}

/// The value of an attribute: `base + level + potential * level / 100 + training` (TP `calcStat`),
/// plus a flat `bonus` (the specialization's).
pub fn value(potential: u8, level: u8, training: u8, bonus: u16) -> u16 {
    ATTRIBUTE_BASE + u16::from(level) + (u16::from(potential) * u16::from(level)) / 100 + u16::from(training) + bonus
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixed(u32);
    impl Rng for Fixed {
        fn below(&mut self, n: u32) -> u32 {
            self.0.min(n - 1)
        }
    }

    #[test]
    fn the_roll_stays_between_8_and_31_and_the_bonus_adds_up_to_7() {
        assert_eq!(roll_potential(&mut Fixed(0), 0), 8);
        assert_eq!(roll_potential(&mut Fixed(23), 0), 31);
        assert_eq!(roll_potential(&mut Fixed(0), 14), 15, "the care bonus of 14 gives +7");
        assert_eq!(roll_potential(&mut Fixed(0), 1), 8, "an odd bonus rounds down");
        assert_eq!(roll_potential(&mut Fixed(23), 14), 31, "capped at 31");
        for roll in 0..24 {
            for bonus in 0..=14 {
                let p = roll_potential(&mut Fixed(roll), bonus);
                assert!((POTENTIAL_MIN..=POTENTIAL_MAX).contains(&p), "{roll} {bonus}");
            }
        }
    }

    #[test]
    fn the_cap_runs_from_77_to_100() {
        assert_eq!(training_cap(8), 77);
        assert_eq!(training_cap(20), 89);
        assert_eq!(training_cap(31), 100);
        for p in POTENTIAL_MIN..=POTENTIAL_MAX {
            assert!((77..=100).contains(&training_cap(p)), "{p}");
        }
    }

    #[test]
    fn the_value_follows_the_tamapoke_formula_with_a_base_of_ten() {
        // the worked example of the values document: level 16, potential 20
        assert_eq!(value(20, 16, 0, 0), 29);
        assert_eq!(value(20, 16, training_cap(20), 0), 118);
        assert_eq!(value(20, 100, training_cap(20), 0), 219);
        assert_eq!(value(31, 1, 0, 0), 11);
        assert_eq!(value(20, 16, 0, 10), 39, "the flat bonus of a specialization");
    }

    #[test]
    fn the_five_attributes_have_their_own_positions() {
        for (i, a) in Attribute::ALL.iter().enumerate() {
            assert_eq!(a.index(), i);
        }
    }
}
