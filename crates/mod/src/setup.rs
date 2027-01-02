//! Finds the game's functions, and puts the mod's own in front of them.

use crate::log;
#[cfg(feature = "recorder")]
use crate::recorder::{self, Recorder};
use crate::scripts;
use crate::session::{Players, Record, Session};
use garageskips_core::config::Config;
use garageskips_core::memory::Memory;
use garageskips_game::hook;
use garageskips_game::locate::{self, Places, Site};
use garageskips_game::module::GameModule;
use garageskips_game::movies::{self, MOVIE_PLAYER, STOP_MOVIE};
use garageskips_game::process::Process;
use garageskips_game::scenes::{self, FADES, Parts, SCENE_PLAYER, SET_FADE, SKIP_SCENE};
use garageskips_game::sound::{self, SCENE_WAIT, SET_VOLUME, SOUND, Sound};
use garageskips_game::windows::{self, RUN_WINDOW};
use std::time::{Duration, Instant};

/// Sets everything up and looks after it until the game ends. `shared` tells whether
/// ac6-roguelike changes the same functions.
pub fn run(module: &GameModule, config: &Config, shared: bool) {
    let places = scan(module, shared);
    let run_window = find(module, &places, RUN_WINDOW);
    // Hooks overwrite the start of a function, so this is the time to look at them.
    let original = run_window.and_then(|run| Process.u64(run));
    #[cfg(feature = "recorder")]
    let recorder = config.write_log.then(|| Recorder::new(module, &places));
    if shared {
        wait_for_roguelike(run_window.zip(original));
    }
    #[cfg(feature = "recorder")]
    let record = recorder.map(Recorder::start);
    #[cfg(not(feature = "recorder"))]
    let record = None;
    install(module, &places, config.clone(), run_window, record);
    log!("--- ready");
    loop {
        for address in hook::repair() {
            log!(
                "the hook at +{:#x} was undone by the game, installed again",
                module.rva(address)
            );
        }
        std::thread::sleep(Duration::from_secs(5));
    }
}

/// Searches for the functions. Next to ac6-roguelike this happens as early as can be, when the game may not have
/// its code ready yet, so it tries for a while.
fn scan(module: &GameModule, early: bool) -> Places {
    const RETRY: Duration = Duration::from_millis(250);
    const TRIES: u32 = 12;
    let sites: &[&[Site]] = &[
        &[windows::SITE, movies::SITE],
        &scenes::SITES,
        &sound::SITES,
        #[cfg(feature = "recorder")]
        &recorder::SITES,
    ];
    let sites = sites.concat();
    let mut places = locate::scan(module, &sites);
    for _ in 1..TRIES {
        if !early || places.is_complete() {
            break;
        }
        std::thread::sleep(RETRY);
        places = locate::scan(module, &sites);
    }
    places
}

/// The address for this name, if the search left no doubt.
pub fn find(module: &GameModule, places: &Places, name: &str) -> Option<u64> {
    match places.only(name) {
        Ok(one) => {
            log!("{name}: +{:#x}", module.rva(one));
            Some(one)
        }
        Err(count) => {
            log!("ERROR: {name}: {count} places match");
            None
        }
    }
}

fn scene_player(module: &GameModule, places: &Places) -> Option<scenes::Player> {
    // Each is looked for, so that the log has all that are missing.
    let [player, skip, fades, set_fade] =
        [SCENE_PLAYER, SKIP_SCENE, FADES, SET_FADE].map(|name| find(module, places, name));
    let parts = Parts {
        player: player?,
        skip: skip?,
        fades: fades?,
        set_fade: set_fade?,
    };
    // SAFETY: each pattern identified exactly one place.
    Some(unsafe { scenes::Player::new(module, parts) })
}

fn movie_player(module: &GameModule, places: &Places) -> Option<movies::Player> {
    let [slot, stop] = [MOVIE_PLAYER, STOP_MOVIE].map(|name| find(module, places, name));
    // SAFETY: the pattern identified exactly one place, which calls the function.
    Some(unsafe { movies::Player::new(slot?, stop?) })
}

/// Without this, the first words of a mission are faded in if its startup scene is skipped.
fn sound(module: &GameModule, places: &Places) -> Option<Sound> {
    let [sound, set_volume, scene_wait] = [SOUND, SET_VOLUME, SCENE_WAIT].map(|name| find(module, places, name));
    let parts = sound::Parts {
        sound: sound?,
        set_volume: set_volume?,
        scene_wait: scene_wait?,
    };
    // SAFETY: each pattern identified exactly one place.
    Some(unsafe { Sound::new(parts) })
}

/// Logs whether a function of the game was replaced, and returns it.
pub fn report(what: &str, result: Result<(), String>) -> bool {
    match &result {
        Ok(()) => log!("{what}: followed"),
        Err(e) => log!("ERROR: {what}: not followed, {e}"),
    }
    result.is_ok()
}

/// Waits until ac6-roguelike has replaced its functions, to put the hooks of this mod on top of its own. The other
/// way round, it would not find what it looks for. `window` is the function that runs windows, which it replaces
/// late, and what that one started with.
fn wait_for_roguelike(window: Option<(u64, u64)>) {
    const LONGEST: Duration = Duration::from_secs(30);
    /// It replaces a few more after that one.
    const REST: Duration = Duration::from_secs(3);
    let start = Instant::now();
    let replaced = || window.is_some_and(|(at, before)| Process.u64(at) != Some(before));
    while !replaced() && start.elapsed() < LONGEST {
        std::thread::sleep(Duration::from_millis(100));
    }
    if replaced() {
        std::thread::sleep(REST);
        log!("ac6-roguelike is ready, adding to its changes");
    } else {
        log!("WARNING: ac6-roguelike did not replace the function for windows, going on without it");
    }
}

/// Has the settings applied from now on, as far as the game has what they need. All of them depend on `run_window`, the
/// function that runs windows.
fn install(module: &GameModule, places: &Places, mut config: Config, run_window: Option<u64>, record: Option<Record>) {
    // Everything is looked for before anything is decided, so that the log has all that is missing.
    let scenes = scene_player(module, places);
    let movies = movie_player(module, places);
    let sound = sound(module, places);
    if config.skips_scenes() && scenes.is_none() {
        log!("ERROR: launch, startup and mission scenes cannot be skipped");
        config.keep_scenes();
    }
    if config.skips_movies() && movies.is_none() {
        log!("ERROR: briefings and movies cannot be skipped");
        config.keep_movies();
    }
    let handled = run_window.is_some_and(|run| {
        let sound = sound.filter(|sound| config.disable_startup_scenes && report("volume", sound.follow()));
        let players = Players { scenes, movies, sound };
        let session = Box::new(Session::new(&config, players, record));
        // SAFETY: the pattern identified exactly one place, inside the game's code.
        report("windows", unsafe { windows::handle(run, session) })
    });
    if handled {
        scripts::watch(&config);
    } else {
        log!("ERROR: nothing can be hidden or skipped");
    }
}
