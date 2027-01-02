//! Changes the scripts of the garage and the missions while the game runs: the garage's voices and scenes end before they
//! start, and no mission waits for a scene that was skipped.

use crate::log;
use garageskips_core::config::Config;
use garageskips_core::esd::{self, Change, Contents};
use garageskips_core::garage::{self, GARAGE};
use garageskips_core::memory::Memory;
use garageskips_core::missions;
use garageskips_core::sync::lock;
use garageskips_game::locate;
use garageskips_game::process::Process;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::Duration;

/// What is to change, each with what it is good for.
type Changes = Vec<(String, Vec<Change>)>;

static CHANGES: Mutex<Changes> = Mutex::new(Vec::new());
static WAITING: AtomicBool = AtomicBool::new(false);

/// Which scripts are to change.
#[derive(Clone, Copy)]
pub struct Wanted {
    pub garage: bool,
    pub missions: bool,
}

impl Wanted {
    /// `scenes` tells whether scenes can be skipped.
    pub fn new(config: &Config, scenes: bool) -> Self {
        Self {
            garage: config.disable_garage_dialogue,
            missions: scenes && (config.disable_launch_and_return_scenes || config.disable_mission_scenes),
        }
    }
}

/// Looks for the scripts from now on, and has what is to change ready for [`apply`]. The game loads them again and
/// again, so this goes on until the game ends.
pub fn watch(wanted: Wanted) {
    const PAUSE: Duration = Duration::from_millis(250);
    std::thread::spawn(move || {
        let mut reported = Vec::new();
        loop {
            let (changes, errors) = find(wanted);
            let any = !changes.is_empty();
            *lock(&CHANGES) = changes;
            WAITING.store(any, SeqCst);
            for e in errors {
                if !reported.contains(&e) {
                    log!("ERROR: {e}");
                    reported.push(e);
                }
            }
            std::thread::sleep(PAUSE);
        }
    });
}

/// What is to change, and what went wrong. Nothing to change is also the answer while no such script is loaded.
fn find(wanted: Wanted) -> (Changes, Vec<String>) {
    let (mut changes, mut errors) = (Vec::new(), Vec::new());
    let machines = locate::singleton("EsdRepository").map(|repository| esd::machines(&Process, repository));
    for machine in machines.into_iter().flatten() {
        let name = &machine.name;
        let garage = wanted.garage && name == GARAGE;
        if !garage && !(wanted.missions && missions::is_mission(name)) {
            continue;
        }
        let Some(script) = Contents::read(&Process, &machine) else {
            errors.push(format!("the script {name} cannot be read"));
            continue;
        };
        let found = if garage {
            vec![
                ("the garage's voices are skipped".into(), garage::voice_changes(&script)),
                ("the garage's scenes are skipped".into(), garage::scene_changes(&script)),
            ]
        } else {
            vec![(
                format!("{name} does not wait for a scene"),
                missions::wait_changes(&script),
            )]
        };
        for (what, found) in found {
            match found {
                Ok(found) if found.is_empty() => {}
                Ok(found) => changes.push((what, found)),
                Err(e) => errors.push(format!("not done: {what}: {e}")),
            }
        }
    }
    (changes, errors)
}

/// Makes the changes that were found. Has to be called on the game's thread, often.
pub fn apply() {
    if !WAITING.load(SeqCst) || !WAITING.swap(false, SeqCst) {
        return;
    }
    for (what, changes) in std::mem::take(&mut *lock(&CHANGES)) {
        let made = changes.iter().filter(|c| {
            // SAFETY: the script's own data, which still holds what it did a moment ago. What replaces it means as much to
            // the game.
            Process.u64(c.place) == Some(c.now) && unsafe { Process.write(c.place, &c.to.to_le_bytes()) }
        });
        log!("{what}: {} of {} places changed", made.count(), changes.len());
    }
}
