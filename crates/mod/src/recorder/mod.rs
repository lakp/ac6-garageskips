//! Records what the game does, to learn what the settings have to change. Nothing here changes how the game behaves.

mod code;
mod files;
mod hooks;

use crate::TESTED;
use crate::log;
use crate::session::Record;
use crate::setup::{find, report};
use code::{CodeSaver, SharedSaver};
use files::MachineSaver;
use garageskips_core::memory::Memory;
use garageskips_game::commands::{self, GIVE_FIXED, Place};
use garageskips_game::locate::{self, Places, Site};
use garageskips_game::menu::{self, CREATE_STEP};
use garageskips_game::module::{GameModule, game_version};
use garageskips_game::process::Process;
use garageskips_game::windows::RUN_WINDOW;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Functions of 1.09.1 to save, and how many levels of calls to follow. The results screen has two that show
/// rewards, one after the other, and the second may be the one for emblems and blueprints.
/// The others are about scenes: whether one may be skipped, what follows a skip, and how one is made.
const KNOWN: [(u64, u32); 10] = [
    (0xE9_D220, 2),
    (0xE9_8450, 4),
    (0xE9_D2B0, 2),
    (0xE9_8490, 4),
    (0x11E_CC40, 1),
    (0x11E_DE60, 2),
    (0x11E_BD00, 2),
    (0x11E_D180, 2),
    (0x11F_0F90, 2),
    (0x11F_3BC0, 2),
];

/// What only the recorder looks for.
pub const SITES: [Site; 2] = [menu::SITE, commands::SITE];

pub struct Recorder {
    module: GameModule,
    code: SharedSaver,
    create_step: Option<u64>,
    commands: Option<Place>,
}

impl Recorder {
    /// Saves what the functions look like, so this has to come before they are replaced.
    pub fn new(module: &GameModule, places: &Places) -> Self {
        let create_step = find(module, places, CREATE_STEP);
        let commands = find(module, places, GIVE_FIXED).and_then(|give| {
            let place = commands::find(module, give);
            place
                .inspect_err(|e| log!("ERROR: the function for commands was not found: {e}"))
                .ok()
        });
        let mut code = CodeSaver::new();
        for function in create_step.into_iter().chain(places.only(RUN_WINDOW)) {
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
        let tested = game_version().as_deref() == Some(TESTED);
        for (place, depth) in KNOWN.iter().filter(|_| tested) {
            let saved = code.save(module, module.base + place, *depth);
            log!("code at +{place:#x}: {saved} functions saved");
        }
        Self {
            module: module.clone(),
            code: Arc::new(Mutex::new(code)),
            create_step,
            commands,
        }
    }

    /// Follows the menu steps and commands from now on, and returns what is to be told about the windows.
    pub fn start(self) -> Record {
        let Self { module, code, .. } = self;
        if let Some(function) = self.create_step {
            // SAFETY: the pattern identified exactly one place, inside the game's code.
            report("menu steps", unsafe {
                menu::observe(function, hooks::steps(&module, &code))
            });
        }
        if let Some(place) = self.commands {
            // SAFETY: found from the function that the pattern identified.
            report("commands", unsafe { commands::observe(place, hooks::command_log()) });
        }
        let record = Box::new(hooks::window_events(&module, &code));
        std::thread::spawn(move || code::save_users(&module, &code));
        std::thread::spawn(save_machines);
        record
    }
}

/// Saves the state machines that are new, until the game ends.
fn save_machines() {
    const PAUSE: Duration = Duration::from_secs(5);
    let mut machines = MachineSaver::default();
    loop {
        if let Some(repository) = locate::singleton("EsdRepository") {
            machines.run(repository);
        }
        std::thread::sleep(PAUSE);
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
