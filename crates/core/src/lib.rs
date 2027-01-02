//! Everything that can be built and tested without the game.
//!
//! Code that reads game structures goes through [`memory::Memory`], so tests can
//! hand it a fake address space.

pub mod code;
pub mod config;
pub mod esd;
pub mod memory;
pub mod pattern;
pub mod scenes;
pub mod skips;
pub mod texts;
pub mod watch;
pub mod windows;
