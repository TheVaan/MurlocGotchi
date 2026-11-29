//! Game logic: the state of one murloc and how it changes with time. `no_std`, no hardware, no
//! clock and no random source of its own; both are passed in, so every rule can be tested over
//! hours and days on the host.
//!
//! The numbers follow `docs/planung/05-spielwerte-phase-1.md`.
#![cfg_attr(not(test), no_std)]
// `is_multiple_of` needs a newer Rust than the ESP toolchain may have; `% n == 0` works everywhere.
#![allow(unknown_lints, clippy::manual_is_multiple_of)]

pub mod actions;
pub mod attributes;
pub mod battle;
pub mod enemies;
pub mod game;
pub mod night;
pub mod rng;
pub mod save;
pub mod settings;
pub mod specialization;
pub mod time;
pub mod values;

pub use actions::{ActionError, Costs, FightReward, Outcome, Trained, Training};
pub use attributes::Attribute;
pub use specialization::{Offer as SpecializationOffer, Specialization};
pub use battle::{Battle, BattleAction, BattleOutcome, Side, Strike, TurnReport};
pub use enemies::{Enemy, EnemyKind};
pub use game::{Advance, Area, Catchup, Game, Needs, SleepOrigin, Stage};
pub use night::InvalidTimezone;
pub use save::{DecodeError, LoadError, Loaded, SaveData};
pub use settings::{Language, Settings};
pub use rng::{Rng, XorShift32};
