//! Bindings to the running game. Windows only; the game runs as a Windows process under Proton too.
#![cfg(windows)]

pub mod app;
pub mod hook;
pub mod locate;
pub mod module;
pub mod movies;
pub mod process;
pub mod scenes;
pub mod sound;
pub mod windows;

// Only to record the game.
#[cfg(feature = "recorder")]
pub mod capture;
#[cfg(feature = "recorder")]
pub mod commands;
#[cfg(feature = "recorder")]
pub mod extent;
#[cfg(feature = "recorder")]
pub mod menu;
#[cfg(feature = "recorder")]
pub mod objects;
#[cfg(feature = "recorder")]
pub mod survey;
