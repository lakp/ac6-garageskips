//! Plays movies like the game.

use super::windows::WINDOW;
use std::ptr::{addr_of, addr_of_mut};

std::arch::global_asm!(
// Where the game stops a movie. Nothing runs this.
".p2align 4",
".globl movie_site",
"movie_site:",
".byte 0x48, 0x8B, 0x0D",
".long {movies} - . - 4",
".byte 0x33, 0xD2",
"call {on_stop}",
".byte 0x90, 0x48, 0x8B, 0xB7, 0xD0, 0, 0, 0, 0x48, 0x85, 0xF6",
"ret",
    on_stop = sym on_stop,
    movies = sym MOVIES,
);

unsafe extern "system" {
    pub fn movie_site();
}

/// The pointer to the player for movies, which has the main movie at +0xf0.
static mut MOVIES: u64 = 0;
static mut MOVIE_PLAYER: [u64; 64] = [0; 64];
const MAIN_MOVIE: usize = 0xF0 / 8;

extern "system" fn on_stop(player: *mut u64, which: i32) -> bool {
    assert_eq!(which, 0, "the main movie");
    // SAFETY: only called with the player above.
    unsafe { player.add(MAIN_MOVIE).write_volatile(0) };
    true
}

pub fn start_movie() {
    // SAFETY: there is only one thread that touches it.
    unsafe {
        let player = addr_of_mut!(MOVIE_PLAYER).cast::<u64>();
        player.add(MAIN_MOVIE).write_volatile(addr_of!(WINDOW) as u64);
        addr_of_mut!(MOVIES).write_volatile(player as u64);
    }
}

pub fn is_movie_playing() -> bool {
    // SAFETY: as above.
    unsafe { addr_of!(MOVIE_PLAYER).cast::<u64>().add(MAIN_MOVIE).read_volatile() != 0 }
}
