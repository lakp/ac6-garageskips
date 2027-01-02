//! Saves the machine code of functions, to be read offline.

use crate::log;
use garageskips_core::code::{Read, Width};
use garageskips_core::texts;
use garageskips_game::capture::Capture;
use garageskips_game::locate;
use garageskips_game::module::GameModule;
use std::collections::BTreeSet;
use std::fs::File;
use std::io::Write;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

/// Saves from several threads.
pub type SharedSaver = Arc<Mutex<CodeSaver>>;

/// Writes the machine code of functions to a file: one line for each, with its relative address
/// and its bytes.
pub struct CodeSaver {
    capture: Capture,
    file: Option<File>,
}

impl CodeSaver {
    pub fn new() -> Self {
        let file = log::create("code.txt");
        if let Err(e) = &file {
            log!("ERROR: no code is saved: {e}");
        }
        Self {
            capture: Capture::default(),
            file: file.ok(),
        }
    }

    /// Saves a function and those it calls, up to `depth` levels down, and returns how many.
    pub fn save(&mut self, game: &GameModule, root: u64, depth: u32) -> usize {
        let Some(file) = &mut self.file else { return 0 };
        write(file, game, &self.capture.tree(game, root, depth))
    }

    /// Saves the functions of a class in the same way.
    pub fn save_class(&mut self, game: &GameModule, table: u64, depth: u32) -> usize {
        let Some(file) = &mut self.file else { return 0 };
        write(file, game, &self.capture.class(game, table, depth))
    }
}

fn write(file: &mut File, game: &GameModule, functions: &[(u64, Vec<u8>)]) -> usize {
    for (start, bytes) in functions {
        let _ = writeln!(file, "{:x} {}", game.rva(*start), hex(bytes));
    }
    functions.len()
}

pub fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let digit = |d: u8| char::from(DIGITS[usize::from(d)]);
    bytes.iter().flat_map(|b| [digit(b >> 4), digit(b & 15)]).collect()
}

/// Saves the code of the classes it is sent, on another thread, because that takes a while.
pub fn class_saver(module: &GameModule, code: &SharedSaver) -> Sender<u64> {
    let (game, code) = (module.clone(), Arc::clone(code));
    let (classes, new_classes) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut seen = BTreeSet::new();
        for table in new_classes {
            if game.contains(table) && seen.insert(table) {
                let mut code = code.lock().unwrap_or_else(PoisonError::into_inner);
                let saved = code.save_class(&game, table, 2);
                log!("code of class +{:#x}: {saved} functions saved", game.rva(table));
            }
        }
    });
    classes
}

/// Finds and saves the code that opens the windows the mod is to hide, and the code that looks up which scenes and
/// movies a mission has. Takes seconds, so run it on a thread of its own.
pub fn save_users(game: &GameModule, code: &SharedSaver) {
    const MOST: usize = 60;
    /// About 70 and 140 functions read the fields below, or others at the same offsets.
    const MOST_READERS: usize = 400;
    let started = Instant::now();
    let save = |why: &str, functions: &BTreeSet<u64>, most: usize, depth: u32| {
        let places: Vec<_> = functions
            .iter()
            .take(most)
            .map(|f| format!("+{:#x}", game.rva(*f)))
            .collect();
        let mut saved = 0;
        for function in functions.iter().take(most) {
            // Others may be waiting for it.
            let mut code = code.lock().unwrap_or_else(PoisonError::into_inner);
            saved += code.save(game, *function, depth);
        }
        log!(
            "USERS of {why}: {} at {}, {saved} functions saved",
            functions.len(),
            places.join(" ")
        );
    };

    let names = locate::window_names(game);
    log!(
        "NAMES of {} windows: {}",
        names.len(),
        names.keys().cloned().collect::<Vec<_>>().join(" ")
    );
    let wanted: Vec<_> = names.iter().filter(|(name, _)| texts::is_wanted(name)).collect();
    let users = locate::users(game, &wanted.iter().flat_map(|(_, places)| *places).copied().collect());
    for (name, places) in wanted {
        let functions: BTreeSet<_> = places.iter().filter_map(|p| users.get(p)).flatten().copied().collect();
        save(name, &functions, MOST, 2);
        // What starts a scene is further away from the key guide that opens over it.
        let levels = if name == KEY_GUIDE { 4 } else { 1 };
        let mut functions = functions;
        for level in 1..=levels {
            let called: Vec<_> = functions.into_iter().take(MOST).collect();
            functions = locate::callers(game, &called);
            save(&format!("these, for {name}, level {level}"), &functions, MOST, 1);
        }
    }

    for (why, fields, needed) in [
        ("a mission's scenes", &SCENES[..], &SCENES[..]),
        ("a mission's movies", &MOVIES, &[MOVIES[0], MOVIES[2]]),
    ] {
        let readers = locate::readers(game, fields);
        // One field alone is at a common offset, which other structures have as well.
        let likely = readers
            .into_iter()
            .filter(|(_, read)| read.len() >= 2 && needed.iter().any(|n| read.contains(n)));
        let readers: BTreeSet<_> = likely.map(|(function, _)| function).collect();
        save(why, &readers, MOST_READERS, 0);
        let readers: Vec<_> = readers.into_iter().collect();
        save(
            &format!("the readers of {why}"),
            &locate::callers(game, &readers),
            MOST_READERS,
            0,
        );
    }
    log!("looking for these took {} ms", started.elapsed().as_millis());
}

/// Opens over scenes and movies that can be skipped.
pub const KEY_GUIDE: &str = "01_CutsceneKeyGuide";
/// Parts of the names of the singletons that may run scenes.
pub const SCENE_PLAYERS: [&str; 4] = ["Cutscene", "CutScene", "Remo", "Movie"];

/// Where a row of MissionParam has the numbers of its launch and return scenes, and of what is said in them.
const SCENES: [Read; 3] = [
    field(Width::Byte, 0x20),
    field(Width::Byte, 0x21),
    field(Width::Word, 0x22),
];
/// The two movies that can follow its results, each with a flag.
const MOVIES: [Read; 4] = [
    field(Width::Double, 0x124),
    field(Width::Double, 0x128),
    field(Width::Double, 0x12C),
    field(Width::Double, 0x130),
];

const fn field(width: Width, offset: u32) -> Read {
    Read { width, offset }
}
