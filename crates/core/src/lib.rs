//! Everything that can be built and tested without the game.
//!
//! Code that reads game structures goes through [`memory::Memory`], so tests can
//! hand it a fake address space.

pub mod config;
pub mod esd;
pub mod garage;
pub mod memory;
pub mod missions;
pub mod movies;
pub mod pattern;
pub mod progress;
pub mod scenes;
pub mod scripts;
pub mod skips;
pub mod sound;
pub mod sync;
pub mod texts;
pub mod watch;
pub mod windows;
