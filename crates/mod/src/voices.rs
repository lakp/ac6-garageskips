//! Has the garage's voices end before they start, by changing the script that plays them.

use crate::log;
use garageskips_core::esd::{self, Change, GARAGE};
use garageskips_core::memory::Memory;
use garageskips_game::locate;
use garageskips_game::process::Process;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

static CHANGES: Mutex<Vec<Change>> = Mutex::new(Vec::new());
static WAITING: AtomicBool = AtomicBool::new(false);

/// Looks for the garage's script from now on, and has what is to change ready for [`apply`]. The game can load the
/// script again, so this goes on until the game ends.
pub fn watch() {
    const PAUSE: Duration = Duration::from_millis(500);
    std::thread::spawn(|| {
        let mut reported = String::new();
        loop {
            match find() {
                Ok(changes) => {
                    let any = !changes.is_empty();
                    *CHANGES.lock().unwrap_or_else(PoisonError::into_inner) = changes;
                    WAITING.store(any, SeqCst);
                }
                Err(e) if e != reported => {
                    log!("ERROR: the garage's voices cannot be skipped: {e}");
                    reported = e;
                }
                Err(_) => {}
            }
            std::thread::sleep(PAUSE);
        }
    });
}

/// Nothing to change is also the answer while the script is not loaded.
fn find() -> Result<Vec<Change>, String> {
    let machines = locate::singleton("EsdRepository").map(|repository| esd::machines(&Process, repository));
    let garage = machines.into_iter().flatten().find(|m| m.name == GARAGE);
    garage.map_or(Ok(Vec::new()), |garage| esd::voice_changes(&Process, &garage))
}

/// Makes the changes that were found. Has to be called on the game's thread, often.
pub fn apply() {
    if !WAITING.load(SeqCst) || !WAITING.swap(false, SeqCst) {
        return;
    }
    let changes = std::mem::take(&mut *CHANGES.lock().unwrap_or_else(PoisonError::into_inner));
    let made = changes.iter().filter(|c| {
        // SAFETY: the script's own data, which still holds what it did a moment ago. It then leads to another of its
        // states.
        Process.u64(c.place) == Some(c.now) && unsafe { Process.write(c.place, &c.to.to_le_bytes()) }
    });
    log!(
        "the garage's voices are skipped: {} of {} places changed",
        made.count(),
        changes.len()
    );
}
