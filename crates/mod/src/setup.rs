//! Finds the game's functions, and puts the mod's own in front of them.

use crate::log;
use crate::recorder::{Found, Recorder};
use crate::scenes::Skipper;
use crate::voices;
use garageskips_core::config::Config;
use garageskips_core::memory::Memory;
use garageskips_core::skips::Skips;
use garageskips_core::watch::{Muter, Verdict};
use garageskips_game::commands;
use garageskips_game::hook;
use garageskips_game::locate::{self, CREATE_STEP, GIVE_FIXED, RUN_WINDOW, SCENE_PLAYER, SKIP_SCENE};
use garageskips_game::menu;
use garageskips_game::module::GameModule;
use garageskips_game::process::Process;
use garageskips_game::scenes::Player;
use garageskips_game::windows::{self, Event, Guard, Tick};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Row of the current mission in `MissionParam`. Without a mission it is -1, and the garage has a row too.
fn mission() -> Option<i32> {
    const CURRENT_MISSION: u64 = 0x24;
    Process.i32(locate::singleton("CSEventState")? + CURRENT_MISSION)
}

/// Sets everything up and looks after it until the game ends. `tested` tells whether this is the version of the
/// game whose addresses are known, and `shared` whether ac6-roguelike changes the same functions.
pub fn run(module: &GameModule, config: &Config, tested: bool, shared: bool) {
    let found = find(module, shared);
    // Hooks overwrite the start of a function, so this is the time to look at them.
    let unchanged = found.run_window.and_then(|run| Process.u64(run));
    let mut recorder = config.write_log.then(|| Recorder::new(module, &found, tested));
    if shared {
        wait_for_roguelike(found.run_window.zip(unchanged));
    }
    install(module, config, &found, recorder.as_ref());
    log!("--- ready");
    if let Some(recorder) = &recorder {
        recorder.save_users();
    }
    loop {
        for address in hook::repair() {
            log!(
                "the hook at +{:#x} was undone by the game, installed again",
                module.rva(address)
            );
        }
        if let Some(recorder) = &mut recorder {
            recorder.save_machines();
        }
        std::thread::sleep(Duration::from_secs(5));
    }
}

fn find(module: &GameModule, shared: bool) -> Found {
    let places = scan(module, shared);
    let function = |name: &str| match places.get(name).map(Vec::as_slice) {
        Some(&[one]) => {
            log!("{name}: +{:#x}", module.rva(one));
            Some(one)
        }
        other => {
            log!("ERROR: {name}: {} places match", other.map_or(0, <[_]>::len));
            None
        }
    };
    let (give, create_step, run_window) = (function(GIVE_FIXED), function(CREATE_STEP), function(RUN_WINDOW));
    let commands = give.and_then(|give| match commands::find(module, give) {
        Ok(place) => Some(place),
        Err(e) => {
            log!("ERROR: the function for commands was not found: {e}");
            None
        }
    });
    let scenes = function(SCENE_PLAYER).zip(function(SKIP_SCENE));
    Found {
        create_step,
        run_window,
        commands,
        scenes,
    }
}

/// Searches for the functions. Next to ac6-roguelike this happens as early as can be, when the game may not have
/// its code ready yet, so it tries for a while.
fn scan(module: &GameModule, early: bool) -> BTreeMap<&'static str, Vec<u64>> {
    const RETRY: Duration = Duration::from_millis(250);
    const TRIES: u32 = 12;
    let mut found = locate::scan(module);
    for _ in 1..TRIES {
        if !early || found.values().all(|places| !places.is_empty()) {
            break;
        }
        std::thread::sleep(RETRY);
        found = locate::scan(module);
    }
    found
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

/// Replaces those of the functions that were found.
fn install(module: &GameModule, config: &Config, found: &Found, recorder: Option<&Recorder>) {
    let report = |what: &str, result: Result<(), String>| {
        match &result {
            Ok(()) => log!("{what}: followed"),
            Err(e) => log!("ERROR: {what}: not followed, {e}"),
        }
        result.is_ok()
    };
    if let Some((function, recorder)) = found.create_step.zip(recorder) {
        // SAFETY: the pattern identified exactly one place, inside the game's code.
        report("menu steps", unsafe { menu::observe(function, recorder.steps()) });
    }
    let windows = found.run_window.is_some_and(|function| {
        let skips = Arc::new(Mutex::new(Skips::new(config.clone())));
        let record = recorder.map(Recorder::windows);
        let guard = guard(Arc::clone(&skips));
        let skipper = found.scenes.filter(|_| config.disable_launch_and_return_scenes);
        let skipper = skipper.map(|(slot, skip)| {
            // SAFETY: the pattern identified exactly one place, which calls it.
            Arc::new(Skipper::new(unsafe { Player::new(module, slot, skip) }, mission))
        });
        let for_frames = skipper.clone();
        let tick: Tick = Box::new(move || {
            // For the frames in which no command runs.
            voices::apply();
            if let Some(skipper) = &for_frames {
                skipper.frame();
            }
        });
        let observer = move |event: Event| {
            if let Some(skipper) = &skipper {
                skipper.window(&event);
            }
            if let Event::Opened { name, window, .. } = &event {
                let mission = mission();
                if matches!(&name[..], "02_MissionResult" | "01_Movie") {
                    log!("MISSION {mission:?} when {name} opened");
                }
                skips
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .opened(name, *window, mission);
            }
            if let Some(record) = &record {
                record(event);
            }
        };
        // SAFETY: as above.
        report("windows", unsafe { windows::observe(function, tick, guard, observer) })
    });
    if !windows {
        log!("ERROR: no windows can be hidden, only the garage's voices");
    }
    if config.disable_launch_and_return_scenes && !(windows && found.scenes.is_some()) {
        log!("ERROR: launch and return scenes cannot be skipped");
    }
    if let Some(place) = found.commands {
        let record = recorder.map(|_| Recorder::commands());
        let observer: commands::Observer = Box::new(move |number, values| {
            voices::apply();
            if let Some(record) = &record {
                record(number, values);
            }
        });
        // SAFETY: found from the function that the pattern identified.
        let followed = report("commands", unsafe { commands::observe(place, observer) });
        if followed && config.disable_garage_dialogue {
            voices::watch();
            return;
        }
    }
    if config.disable_garage_dialogue {
        log!("ERROR: the garage's voices cannot be skipped");
    }
}

/// Keeps windows from opening that the settings hide, and logs each.
fn guard(skips: Arc<Mutex<Skips>>) -> Guard {
    const LOGGED: u32 = 20;
    let muter = Mutex::new(Muter::new(LOGGED));
    Box::new(move |opening| {
        let Some(hidden) = skips.lock().unwrap_or_else(PoisonError::into_inner).hides(opening) else {
            return false;
        };
        let verdict = muter
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .check(format!("{hidden:?}"));
        if verdict != Verdict::Skip {
            log!("HIDDEN {} {hidden:?}", opening.name);
        }
        true
    })
}
