//! Changes the scripts of the garage and the missions while the game runs: the garage's voices and scenes end before they
//! start, its pauses are left out, and no mission waits for a scene that was skipped.

use crate::log;
use garageskips_core::config::Config;
use garageskips_core::esd::{self, Change, Contents, Machine};
use garageskips_core::memory::Memory;
use garageskips_core::scripts::Script;
use garageskips_core::sync::lock;
use garageskips_game::locate;
use garageskips_game::process::Process;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

/// What is to change, each with what it is good for.
type Changes = Vec<(String, Vec<Change>)>;

static CHANGES: Mutex<Changes> = Mutex::new(Vec::new());

/// Looks for the scripts from now on, and has what is to change ready for [`apply`]. The game loads them again and
/// again, so this goes on until the game ends.
pub fn watch(config: &Config) {
    let config = config.clone();
    const PAUSE: Duration = Duration::from_millis(250);
    let wanted: Vec<_> = Script::ALL.into_iter().filter(|s| s.is_wanted(&config)).collect();
    if wanted.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        let mut watcher = Watcher {
            config,
            wanted,
            found: HashMap::new(),
            reported: Vec::new(),
        };
        loop {
            let changes = watcher.find();
            *lock(&CHANGES) = changes;
            std::thread::sleep(PAUSE);
        }
    });
}

struct Watcher {
    config: Config,
    wanted: Vec<Script>,
    /// By the name of a script: where it was, and all that was to change in it.
    found: HashMap<String, (u64, Vec<Change>)>,
    /// The errors that are in the log.
    reported: Vec<String>,
}

impl Watcher {
    /// What is to change now. That is nothing while no such script is loaded.
    fn find(&mut self) -> Changes {
        let mut out = Vec::new();
        let machines = locate::singleton("EsdRepository").map(|repository| esd::machines(&Process, repository));
        for machine in machines.into_iter().flatten() {
            let script = Script::named(&machine.name).filter(|s| self.wanted.contains(s));
            if let Some(script) = script.filter(|_| !self.is_done(&machine)) {
                out.extend(self.look(script, &machine));
            }
        }
        out
    }

    /// Whether all that was found in this script has changed, and the game has not loaded it again.
    fn is_done(&self, machine: &Machine) -> bool {
        self.found.get(&machine.name).is_some_and(|(address, changes)| {
            *address == machine.address && changes.iter().all(|c| Process.u64(c.place) == Some(c.to))
        })
    }

    fn look(&mut self, script: Script, machine: &Machine) -> Changes {
        let name = &machine.name;
        self.found.remove(name);
        let Some(contents) = Contents::read(&Process, machine) else {
            self.report(format!("the script {name} cannot be read"));
            return Vec::new();
        };
        let (mut out, mut failed) = (Vec::new(), false);
        for (what, found) in script.findings(name, &contents, &self.config) {
            match found {
                Ok(changes) if changes.is_empty() => {}
                Ok(changes) => out.push((what, changes)),
                Err(e) => {
                    failed = true;
                    self.report(format!("not done: {what}: {e}"));
                }
            }
        }
        // It may not be complete yet if something is missing, so it is looked at again then.
        if !failed && !out.is_empty() {
            let all = out.iter().flat_map(|(_, changes)| changes).copied().collect();
            self.found.insert(name.clone(), (machine.address, all));
        }
        out
    }

    /// Logs an error once.
    fn report(&mut self, error: String) {
        if !self.reported.contains(&error) {
            log!("ERROR: {error}");
            self.reported.push(error);
        }
    }
}

/// Makes the changes that were found. Has to be called on the game's thread, often.
pub fn apply() {
    let found = std::mem::take(&mut *lock(&CHANGES));
    for (what, changes) in found {
        let made = changes.iter().filter(|c| {
            // SAFETY: the script's own data, which still holds what it did a moment ago. What replaces it means as much to
            // the game.
            Process.u64(c.place) == Some(c.now) && unsafe { Process.write(c.place, &c.to.to_le_bytes()) }
        });
        log!("{what}: {} of {} places changed", made.count(), changes.len());
    }
}
