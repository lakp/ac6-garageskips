//! Bindings to the running game. Windows only; the game runs as a Windows process under Proton too.
#![cfg(windows)]

pub mod app;
pub mod capture;
pub mod commands;
pub mod extent;
pub mod hook;
pub mod locate;
pub mod menu;
pub mod module;
pub mod objects;
pub mod process;
pub mod scenes;
pub mod windows;
