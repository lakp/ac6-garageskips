//! The game's player for movies, `CSMovie`.

use crate::locate::{Lead, Section, Site};
use crate::process::Process;
use garageskips_core::memory::Memory;

/// Where the pointer to the player for movies is.
pub const MOVIE_PLAYER: &str = "MoviePlayer";
/// Stops a movie, for the key that skips it.
pub const STOP_MOVIE: &str = "StopMovie";
/// Where a window with a movie stops it as it goes away.
pub const SITE: Site = Site {
    pattern: "48 8B 0D ?? ?? ?? ?? 33 D2 E8 ?? ?? ?? ?? 90 48 8B B7 D0 00 00 00 48 85 F6",
    leads: &[
        Lead {
            name: MOVIE_PLAYER,
            operand: Some(3),
            to: Section::Data,
        },
        Lead {
            name: STOP_MOVIE,
            operand: Some(10),
            to: Section::Code,
        },
    ],
};

/// `bool (CSMovie*, int which)`: stops a movie, and the one that was to follow.
type Stop = unsafe extern "system" fn(u64, i32) -> bool;

/// The movie that fills the screen. The others are pictures inside menus.
const MAIN: i32 = 0;
/// In `CSMovie`: the main movie, while there is one.
const MOVIE: u64 = 0xF0;

#[derive(Clone, Debug)]
pub struct Player {
    /// Where the game keeps the pointer to `CSMovie`.
    slot: u64,
    stop: Stop,
}

impl Player {
    /// # Safety
    /// Both must be what [`SITE`] found.
    pub unsafe fn new(slot: u64, stop: u64) -> Self {
        Self {
            slot,
            // SAFETY: the caller vouches for the function.
            stop: unsafe { std::mem::transmute::<u64, Stop>(stop) },
        }
    }

    /// Whether there is a main movie. It may still be loading.
    pub fn is_playing(&self) -> bool {
        Process
            .ptr(self.slot)
            .is_some_and(|player| Process.ptr(player + MOVIE).is_some())
    }

    /// Stops the main movie, as the key for it does.
    ///
    /// # Safety
    /// Has to be called on the game's thread.
    pub unsafe fn stop(&self) {
        if let Some(player) = Process.ptr(self.slot) {
            // SAFETY: the game's own object, and the caller vouches for the thread. It may have no movie.
            unsafe { (self.stop)(player, MAIN) };
        }
    }
}
