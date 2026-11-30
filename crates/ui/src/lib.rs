//! Screens, layout and touch handling of the game. It draws into an RGB565 frame buffer and
//! takes assets from a store, so the very same code runs in the firmware and in the simulator.
//!
//! - [`app`]: which screen is shown and what a touch does (the glue to `murlocgotchi_core`)
//! - [`render`]: drawing the screens
//! - [`layout`]: where everything sits on the round panel
//! - [`fb`], [`text`], [`assets`], [`i18n`]: the small parts underneath
#![cfg_attr(not(test), no_std)]
// Newer std helpers may be missing from the ESP toolchain.
#![allow(unknown_lints, clippy::manual_is_multiple_of, clippy::manual_repeat_n)]

extern crate alloc;

pub mod app;
pub mod assets;
pub mod bag;
pub mod battery;
pub mod console;
pub mod creature_meta;
pub mod effects;
pub mod fb;
pub mod fight;
pub mod fishing;
pub mod format;
pub mod i18n;
pub mod layout;
pub mod loading;
pub mod meditation;
pub mod transfer;
pub mod render;
pub mod runes;
pub mod text;
pub mod training;

pub use app::{App, ClockEdit, Event, MiniGame, Pose, Scene};
pub use battery::Battery;
pub use creature_meta::CreatureMeta;
pub use assets::{Assets, Bytes, CacheStats, CachedAssets, FileSource, MemAssets};
pub use fb::Framebuffer;
pub use format::{FormatChoice, FormatState};
pub use loading::LoadingScreen;
pub use transfer::{TransferScreen, TransferStatus, TransferView, PROGRESS_AREA, PULSE_AREA};
pub use training::Session;
pub use render::{effective_skin, installed_skins, preload_paths, preload_plan, preload_rare, Renderer};

#[cfg(test)]
mod tests;
