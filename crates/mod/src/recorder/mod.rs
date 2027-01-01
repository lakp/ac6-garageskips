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
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// Functions of 1.09.1 to save, and how many levels of calls to follow. The results screen has two that show
/// rewards, one after the other, and the second may be the one for emblems and blueprints.
const KNOWN: [(u64, u32); 4] = [(0xE9_D220, 2), (0xE9_8450, 4), (0xE9_D2B0, 2), (0xE9_8490, 4)];

/// Starts the recording and goes on with it until the game ends. `tested` tells whether this is the version of the
/// game whose addresses are known.
pub fn run(module: &GameModule, tested: bool) {
    let code: SharedSaver = Arc::new(Mutex::new(CodeSaver::new()));
    let found = locate::scan(module);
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
    save_first(module, &code, [create, run], commands, tested);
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
