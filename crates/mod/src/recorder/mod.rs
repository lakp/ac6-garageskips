//! Records what the game does, to learn what the settings have to change. Nothing here changes how the game behaves.

mod code;
mod files;
mod hooks;

use crate::log;
use code::{CodeSaver, SharedSaver};
use files::MachineSaver;
use garageskips_core::memory::Memory;
use garageskips_game::commands::{self, Place};
use garageskips_game::hook;
use garageskips_game::locate::{self, CREATE_STEP, GIVE_FIXED, RUN_WINDOW};
use garageskips_game::module::GameModule;
use garageskips_game::process::Process;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Functions of 1.09.1 to save, and how many levels of calls to follow. The results screen has two that show
/// rewards, one after the other, and the second may be the one for emblems and blueprints.
const KNOWN: [(u64, u32); 4] = [(0xE9_D220, 2), (0xE9_8450, 4), (0xE9_D2B0, 2), (0xE9_8490, 4)];

/// Starts the recording and goes on with it until the game ends. `tested` tells whether this is the version of the
/// game whose addresses are known, and `shared` whether ac6-roguelike changes the same functions.
pub fn run(module: &GameModule, tested: bool, shared: bool) {
    let code: SharedSaver = Arc::new(Mutex::new(CodeSaver::new()));
    let found = scan(module, shared);
    let function = |name: &str| match found.get(name).map(Vec::as_slice) {
        Some(&[one]) => {
            log!("{name}: +{:#x}", module.rva(one));
            Some(one)
        }
        other => {
            log!("ERROR: {name}: {} places match", other.map_or(0, <[_]>::len));
            None
        }
    };
    let (give, create, run) = (function(GIVE_FIXED), function(CREATE_STEP), function(RUN_WINDOW));
    let commands = give.and_then(|give| match commands::find(module, give) {
        Ok(place) => Some(place),
        Err(e) => {
            log!("ERROR: the function for commands was not found: {e}");
            None
        }
    });
    // Hooks overwrite the start of a function, so this is the time to look at them.
    let unchanged = run.and_then(|run| Process.u64(run));
    save_first(module, &code, [create, run], commands, tested);
    if shared {
        wait_for_roguelike(run.zip(unchanged));
    }
    hooks::install(module, &code, create, run, commands);
    log!("--- ready");

    let (game, saver) = (module.clone(), Arc::clone(&code));
    std::thread::spawn(move || code::save_users(&game, &saver));
    let mut machines = MachineSaver::default();
    loop {
        for address in hook::repair() {
            log!(
                "the hook at +{:#x} was undone by the game, installed again",
                module.rva(address)
            );
        }
        if let Some(repository) = locate::singleton("EsdRepository") {
            machines.run(repository);
        }
        std::thread::sleep(Duration::from_secs(5));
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

fn save_first(
    module: &GameModule,
    code: &SharedSaver,
    hooked: [Option<u64>; 2],
    commands: Option<Place>,
    tested: bool,
) {
    let mut code = code.lock().unwrap_or_else(PoisonError::into_inner);
    for function in hooked.into_iter().flatten() {
        code.save(module, function, 1);
    }
    if let Some(Place { handler, entry }) = commands {
        let saved = code.save(module, handler, 3);
        log!(
            "commands: +{:#x}, in the table at +{:#x}: {saved} functions saved",
            module.rva(handler),
            module.rva(entry)
        );
    }
    for (place, depth) in KNOWN.iter().filter(|_| tested) {
        let saved = code.save(module, module.base + place, *depth);
        log!("code at +{place:#x}: {saved} functions saved");
    }
}

/// A value from the game's memory: its class if it points to an object, or the number itself.
fn describe(game: &GameModule, value: u64) -> String {
    if game.contains(value) {
        return format!("+{:#x}", game.rva(value));
    }
    match Process.ptr(value).filter(|table| game.contains(*table)) {
        Some(table) => match game.class_of(value) {
            Some(class) => format!("{class} at {value:x}"),
            None => format!("object of +{:#x} at {value:x}", game.rva(table)),
        },
        None => format!("{value:x}"),
    }
}
