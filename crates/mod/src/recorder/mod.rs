//! Records what the game does, to learn what the settings have to change. Nothing here changes how the game behaves.

mod code;
mod files;
mod hooks;

use crate::log;
use code::{CodeSaver, SharedSaver};
use files::MachineSaver;
use garageskips_core::memory::Memory;
use garageskips_game::commands::{Observer, Place};
use garageskips_game::locate;
use garageskips_game::menu::Step;
use garageskips_game::module::GameModule;
use garageskips_game::process::Process;
use garageskips_game::windows::Event;
use std::sync::{Arc, Mutex, PoisonError};

/// Functions of 1.09.1 to save, and how many levels of calls to follow. The results screen has two that show
/// rewards, one after the other, and the second may be the one for emblems and blueprints.
const KNOWN: [(u64, u32); 4] = [(0xE9_D220, 2), (0xE9_8450, 4), (0xE9_D2B0, 2), (0xE9_8490, 4)];

/// The game's functions that were found.
#[derive(Clone, Copy, Debug)]
pub struct Found {
    pub create_step: Option<u64>,
    pub run_window: Option<u64>,
    pub commands: Option<Place>,
    /// Where the pointer to the player for scenes is, and the function that skips one.
    pub scenes: Option<(u64, u64)>,
}

pub struct Recorder {
    module: GameModule,
    code: SharedSaver,
    machines: MachineSaver,
}

impl Recorder {
    /// Saves what the functions look like, so this has to come before they are replaced. `tested` tells whether this
    /// is the version of the game whose addresses are known.
    pub fn new(module: &GameModule, found: &Found, tested: bool) -> Self {
        let code: SharedSaver = Arc::new(Mutex::new(CodeSaver::new()));
        save_first(
            module,
            &code,
            [found.create_step, found.run_window],
            found.commands,
            tested,
        );
        Self {
            module: module.clone(),
            code,
            machines: MachineSaver::default(),
        }
    }

    pub fn steps(&self) -> impl Fn(Step) + Send + Sync + use<> {
        hooks::steps(&self.module, &self.code)
    }

    pub fn windows(&self) -> impl Fn(Event) + Send + Sync + use<> {
        hooks::window_events(&self.module, &self.code)
    }

    pub fn commands() -> Observer {
        hooks::command_log()
    }

    /// Saves the code that uses the windows and scenes, on a thread of its own.
    pub fn save_users(&self) {
        let (game, saver) = (self.module.clone(), Arc::clone(&self.code));
        std::thread::spawn(move || code::save_users(&game, &saver));
    }

    /// Saves the state machines that are new.
    pub fn save_machines(&mut self) {
        if let Some(repository) = locate::singleton("EsdRepository") {
            self.machines.run(repository);
        }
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
