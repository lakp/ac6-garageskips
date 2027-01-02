//! Each file stands in for one part of the game, with the code that the DLL looks for there.

mod commands;
mod movies;
mod scenes;
mod sound;
mod steps;
mod windows;

use commands::run_command;
use movies::{is_movie_playing, start_movie};
use scenes::{Played, play};
use sound::start_mission;
use std::ffi::c_void;
use std::hint::black_box;
use std::ptr::{addr_of, null_mut};
use std::thread::sleep;
use std::time::Duration;
use steps::make_step;
use windows::{BRIEFING, DATA_LOG, EQUIP, LIST, MODAL, MOVIE, REWARD, TOAST, WINDOW, show, show_kind};

unsafe extern "system" {
    fn LoadLibraryA(name: *const u8) -> *mut c_void;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn CreateWindowExA(
        ex: u32,
        class: *const u8,
        name: *const u8,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: *mut c_void,
        menu: *mut c_void,
        instance: *mut c_void,
        param: *mut c_void,
    ) -> *mut c_void;
}

/// The DLL waits for one.
fn open_window() {
    const VISIBLE_POPUP: u32 = 0x9000_0000;
    let (class, name, none) = (c"STATIC".as_ptr().cast(), c"game".as_ptr().cast(), null_mut());
    // SAFETY: both names are null-terminated.
    let window = unsafe { CreateWindowExA(0, class, name, VISIBLE_POPUP, 0, 0, 200, 200, none, none, none, none) };
    assert!(!window.is_null(), "no window; is a display available?");
}

/// For tables of functions that nobody calls.
extern "system" fn nothing() {}

/// Does nothing if the DLL is not to record: with "off" as the argument.
fn wait_until_ready(mode: &str) {
    let log = || std::fs::read_to_string("ac6-garageskips.log").unwrap_or_default();
    if mode == "off" {
        return sleep(Duration::from_secs(8));
    }
    for _ in 0..300 {
        sleep(Duration::from_millis(100));
        let log = log();
        let recorded = mode == "release" || log.contains("looking for these took");
        if log.contains("--- ready") && recorded {
            return;
        }
    }
    panic!("the DLL did not start");
}

pub fn main() {
    let mode = std::env::args().nth(1).expect("record, release, off, none or both");
    black_box((
        steps::create_site as *const (),
        scenes::skip_site as *const (),
        scenes::fade_site as *const (),
        movies::movie_site as *const (),
        sound::volume_site as *const (),
        addr_of!(EQUIP),
        addr_of!(REWARD),
    ));
    // SAFETY: both names are null-terminated.
    unsafe {
        if mode == "both" {
            assert!(!LoadLibraryA(c"ac6_roguelike.dll".as_ptr().cast()).is_null());
        }
        let library = LoadLibraryA(c"ac6_garageskips.dll".as_ptr().cast());
        assert!(!library.is_null(), "the DLL did not load");
    }
    open_window();
    wait_until_ready(&mode);

    // With "none", every setting is off.
    let hides = mode != "none";
    let window = addr_of!(WINDOW) as u64;
    show(black_box(&REWARD), 0, window, false);
    show(black_box(&MODAL), 2_103_000, window, hides);
    show(black_box(&MODAL), 2_001_100, window, hides);
    show(black_box(&TOAST), 1_500_001, window, hides);
    show(black_box(&LIST), 0, window, false);
    start_movie();
    show(black_box(&BRIEFING), 0, window + 0x10, hides);
    show(black_box(&EQUIP), 0, window, false);
    assert_eq!(is_movie_playing(), !hides, "the movie of a hidden window has to stop");
    start_movie();
    show(black_box(&BRIEFING), 0, window + 0x20, false);
    assert!(is_movie_playing(), "this one is to be seen");
    show(black_box(&EQUIP), 0, window, false);
    show_kind(black_box(&REWARD), 0, 1, window, false);
    show_kind(black_box(&REWARD), 0, 2, window, hides);
    show_kind(black_box(&REWARD), 0, 3, window, hides);
    show_kind(black_box(&REWARD), 0, 4, window, hides);
    show_kind(black_box(&REWARD), 0, 5, window, hides);
    show_kind(black_box(&REWARD), 0, 6, window, false);
    show(black_box(&DATA_LOG), 0, window, hides);
    // It follows no mission.
    show(black_box(&MOVIE), 2000, window, false);
    let startup = if hides { Played::Never } else { Played::ToTheEnd };
    assert_eq!(play(200_010, false, 20), startup, "the AC starts up");
    assert_eq!(play(200_012, true, 20), startup, "one that the player may not skip");
    start_mission(hides);
    let late = if hides { Played::For(1) } else { Played::ToTheEnd };
    assert_eq!(play(200_011, true, 0), late, "one that is there already");
    assert_eq!(play(210_001, false, 20), startup, "one that missions share");
    assert_eq!(
        play(10_000_010, false, 20),
        Played::ToTheEnd,
        "the story, but in no mission"
    );
    run_command([226, 2_101_030, 0]);
    run_command([1, 91_000_000, 0]);
    make_step();
    sleep(Duration::from_millis(500));
    println!("host finished: {mode}");
    std::process::exit(0);
}
