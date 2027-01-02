//! Has the garage's voices and scenes end before they start, by changing the script that plays them.

use crate::log;
use garageskips_core::esd::{self, Change, Contents};
use garageskips_core::garage::{self, GARAGE};
use garageskips_core::memory::Memory;
use garageskips_core::sync::lock;
use garageskips_game::locate;
use garageskips_game::process::Process;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::Duration;

static CHANGES: Mutex<Vec<Change>> = Mutex::new(Vec::new());
static WAITING: AtomicBool = AtomicBool::new(false);

/// Looks for the garage's script from now on, and has what is to change ready for [`apply`]. The game can load the
/// script again, so this goes on until the game ends.
pub fn watch() {
    const PAUSE: Duration = Duration::from_millis(500);
    std::thread::spawn(|| {
        let mut reported = Vec::new();
        loop {
            let (changes, errors) = find();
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

/// What is to change, and what went wrong. Nothing to change is also the answer while the script is not loaded.
fn find() -> (Vec<Change>, Vec<String>) {
    let machines = locate::singleton("EsdRepository").map(|repository| esd::machines(&Process, repository));
    let machine = machines.into_iter().flatten().find(|m| m.name == GARAGE);
    let (mut changes, mut errors) = (Vec::new(), Vec::new());
    let Some(machine) = machine else {
        return (changes, errors);
    };
    let Some(script) = Contents::read(&Process, &machine) else {
        errors.push("the garage's script cannot be read".into());
        return (changes, errors);
    };
    for (what, found) in [
        ("voices", garage::voice_changes(&script)),
        ("scenes", garage::scene_changes(&script)),
    ] {
        match found {
            Ok(found) => changes.extend(found),
            Err(e) => errors.push(format!("the garage's {what} cannot be skipped: {e}")),
        }
    }
    (changes, errors)
}

/// Makes the changes that were found. Has to be called on the game's thread, often.
pub fn apply() {
    if !WAITING.load(SeqCst) || !WAITING.swap(false, SeqCst) {
        return;
    }
    let changes = std::mem::take(&mut *lock(&CHANGES));
    let made = changes.iter().filter(|c| {
        // SAFETY: the script's own data, which still holds what it did a moment ago. It then leads to another of its
        // states.
        Process.u64(c.place) == Some(c.now) && unsafe { Process.write(c.place, &c.to.to_le_bytes()) }
    });
    log!(
        "the garage's voices and scenes are skipped: {} of {} places changed",
        made.count(),
        changes.len()
    );
}
