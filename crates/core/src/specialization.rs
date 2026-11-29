//! The three specializations a murloc can choose at level 10 (`docs/planung/10-spielwerte-phase-2.md`,
//! section 4). Each has a pair of attributes it is good at: the pair gets a flat bonus on its value,
//! and the offer is made for the pair that is strongest at that moment.
use crate::attributes::Attribute;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Specialization {
    /// Strength and stamina: tough, hits hard.
    Warrior,
    /// Agility and strength: fast, critical.
    Tidehunter,
    /// Intellect and spirit: spells and healing.
    Oracle,
}

impl Specialization {
    pub const ALL: [Specialization; 3] = [Specialization::Warrior, Specialization::Tidehunter, Specialization::Oracle];

    /// The two attributes of the specialization.
    pub const fn pair(self) -> (Attribute, Attribute) {
        match self {
            Specialization::Warrior => (Attribute::Strength, Attribute::Stamina),
            Specialization::Tidehunter => (Attribute::Agility, Attribute::Strength),
            Specialization::Oracle => (Attribute::Intellect, Attribute::Spirit),
        }
    }

    pub fn boosts(self, attribute: Attribute) -> bool {
        let (a, b) = self.pair();
        attribute == a || attribute == b
    }

    /// 0 to 2, the order of [`Specialization::ALL`] (the save holds this plus one).
    pub const fn index(self) -> u8 {
        self as u8
    }

    pub fn from_index(i: u8) -> Option<Self> {
        Self::ALL.get(usize::from(i)).copied()
    }
}

/// What is offered: the specializations from which the player may choose, the strongest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Offer {
    choices: [Option<Specialization>; 3],
}

impl Offer {
    pub(crate) fn new(choices: [Option<Specialization>; 3]) -> Self {
        Self { choices }
    }

    /// The one with the highest pair sum.
    pub fn recommended(&self) -> Specialization {
        self.choices[0].unwrap_or(Specialization::Warrior)
    }

    pub fn choices(&self) -> impl Iterator<Item = Specialization> + '_ {
        self.choices.iter().flatten().copied()
    }

    pub fn len(&self) -> usize {
        self.choices.iter().flatten().count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn contains(&self, s: Specialization) -> bool {
        self.choices().any(|c| c == s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_attribute_belongs_to_the_specializations_of_the_plan() {
        assert_eq!(Specialization::Warrior.pair(), (Attribute::Strength, Attribute::Stamina));
        assert_eq!(Specialization::Tidehunter.pair(), (Attribute::Agility, Attribute::Strength));
        assert_eq!(Specialization::Oracle.pair(), (Attribute::Intellect, Attribute::Spirit));
        assert!(Specialization::Oracle.boosts(Attribute::Spirit) && !Specialization::Oracle.boosts(Attribute::Agility));
        // strength is in two pairs, every other attribute in one
        for a in Attribute::ALL {
            let n = Specialization::ALL.iter().filter(|s| s.boosts(a)).count();
            assert_eq!(n, if a == Attribute::Strength { 2 } else { 1 }, "{a:?}");
        }
    }

    #[test]
    fn the_index_round_trips() {
        for s in Specialization::ALL {
            assert_eq!(Specialization::from_index(s.index()), Some(s));
        }
        assert_eq!(Specialization::from_index(3), None);
    }
}
