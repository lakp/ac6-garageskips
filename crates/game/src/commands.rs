//! Observes what the game's state machines tell it to do.
//!
//! A state machine's command goes to a handler object, whose function for commands is the second in
//! its class's table. That entry is replaced here, not the function's code.

use crate::hook;
use crate::locate::{Lead, Section, Site};
use crate::module::GameModule;
use crate::process::Process;
use crate::survey;
use garageskips_core::memory::Memory;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::OnceLock;

/// Gives the player a part at a fixed point in the story. One of the commands leads to it.
pub const GIVE_FIXED: &str = "GiveFixedPart";
pub const SITE: Site = Site {
    pattern: "40 55 56 57 48 83 EC 30 48 C7 44 24 20 FE FF FF FF 48 89 5C 24 50 0F B6 EA 48 8B F9 32 DB \
                  48 8B 05 ?? ?? ?? ?? 48 8B 70 40 48 85 F6 0F 84 ?? ?? ?? ?? 48 8D 44 24 60",
    leads: &[Lead {
        name: GIVE_FIXED,
        operand: None,
        to: Section::Code,
    }],
};

/// `void (Handler*, Command*, Context*)`
type Handler = unsafe extern "system" fn(u64, u64, u64, u64) -> u64;

/// In a command's table of functions: its number, how many values it has, counting the number, and
/// the value at an index.
const NUMBER: u64 = 0x10;
const COUNT: u64 = 0x18;
const VALUE: u64 = 0x20;
/// What a handler starts with: it gets the command's number and compares it to the highest one.
const START: [u8; 14] = [
    0x48, 0x8B, 0x02, 0x48, 0x8B, 0xCA, 0xFF, 0x50, 0x10, 0x48, 0x63, 0xF0, 0x81, 0xFE,
];

/// Gets a command's number and, if it asks for them, its values. `None` is one that is no number.
pub type Observer = Box<dyn Fn(i32, &dyn Fn() -> Vec<Option<i32>>) + Send + Sync>;

static HOOK: OnceLock<(Handler, Observer)> = OnceLock::new();

/// The function for commands, and its entry in its class's table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub handler: u64,
    pub entry: u64,
}

/// Finds them. `give` is the function at [`SITE`].
pub fn find(module: &GameModule, give: u64) -> Result<Place, String> {
    let callers = survey::callers(module, &[give]);
    let handlers: Vec<_> = callers.iter().copied().filter(|f| is_handler(*f)).collect();
    let [handler] = handlers[..] else {
        return Err(format!(
            "{} of {} callers handle commands",
            handlers.len(),
            callers.len()
        ));
    };
    let mut entries = survey::pointers(module, handler);
    // The first entry of the table, just before this one, is a function too.
    entries.retain(|e| Process.u64(e - 8).is_some_and(|f| module.is_code(f)));
    match entries[..] {
        [entry] => Ok(Place { handler, entry }),
        _ => Err(format!("{} classes use the handler", entries.len())),
    }
}

/// Calls `observer`, on the game's thread, before each command goes to whatever the entry holds now.
///
/// # Safety
/// `place` must be from [`find`], given the right function.
pub unsafe fn observe(place: Place, observer: Observer) -> Result<(), String> {
    // Not the handler itself: another mod may have put its own function there since it was found, which has to go on working.
    let current = Process.ptr(place.entry).ok_or("the entry cannot be read")?;
    // SAFETY: the caller vouches for the entry, so this is the handler or what took its place.
    let original = unsafe { std::mem::transmute::<*const (), Handler>(current as _) };
    if HOOK.set((original, observer)).is_err() {
        return Err("already replaced".into());
    }
    // SAFETY: the replacement hands everything on to what the entry holds.
    unsafe { hook::replace_entry(place.entry, observed as *const ()) }
}

fn is_handler(function: u64) -> bool {
    const NEAR: usize = 0x80;
    let start = Process.bytes(function, NEAR).unwrap_or_default();
    memchr::memmem::find(&start, &START).is_some()
}

unsafe extern "system" fn observed(handler: u64, command: u64, context: u64, a4: u64) -> u64 {
    let Some((original, observer)) = HOOK.get() else {
        return 0;
    };
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: the game passes a command.
        if let Some(number) = unsafe { call(command, NUMBER, 0) } {
            // SAFETY: as above.
            observer(number as i32, &|| unsafe { values(command) });
        }
    }));
    // SAFETY: forwards the game's own arguments.
    unsafe { original(handler, command, context, a4) }
}

/// Calls one of a command's own functions, none of which changes anything.
///
/// # Safety
/// `command` must be a command, and `at` one of the three places above.
unsafe fn call(command: u64, at: u64, index: u32) -> Option<u64> {
    let function = Process.ptr(Process.ptr(command)? + at)?;
    // SAFETY: the caller vouches for the function.
    unsafe {
        let function = std::mem::transmute::<*const (), unsafe extern "system" fn(u64, u32) -> u64>(function as _);
        Some(function(command, index))
    }
}

/// The values that follow a command's number.
///
/// # Safety
/// `command` must be a command.
unsafe fn values(command: u64) -> Vec<Option<i32>> {
    const MOST: u32 = 16;
    // SAFETY: the caller vouches for the command.
    unsafe {
        let count = call(command, COUNT, 0).unwrap_or(0) as u32;
        let value = |index| call(command, VALUE, index).and_then(value);
        (1..count.min(MOST)).map(value).collect()
    }
}

/// A number, followed by its type: 1 for `f32`, 2 for `i32`.
fn value(at: u64) -> Option<i32> {
    let number = Process.i32(at)?;
    match Process.i32(at + 8)? {
        1 => Some(f32::from_bits(number as u32) as i32),
        2 => Some(number),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering::SeqCst};

    /// What a command went through, one digit for each.
    static PATH: AtomicU64 = AtomicU64::new(0);
    static ENTRY: AtomicU64 = AtomicU64::new(0);

    fn pass(digit: u64) {
        PATH.store(PATH.load(SeqCst) * 10 + digit, SeqCst);
    }

    unsafe extern "system" fn game(_: u64, _: u64, _: u64, _: u64) -> u64 {
        pass(3);
        7
    }

    /// The function that another mod has put in front of the game's.
    unsafe extern "system" fn other_mod(handler: u64, command: u64, context: u64, a4: u64) -> u64 {
        pass(2);
        // SAFETY: the same arguments.
        unsafe { game(handler, command, context, a4) }
    }

    extern "system" fn number(_: u64, _: u32) -> u64 {
        250
    }

    #[test]
    fn keeps_what_another_mod_put_there() {
        let entry = ENTRY.as_ptr() as u64;
        let place = Place {
            handler: game as *const () as u64,
            entry,
        };
        ENTRY.store(other_mod as *const () as u64, SeqCst);
        let observer = |number, _: &dyn Fn() -> Vec<Option<i32>>| {
            assert_eq!(number, 250);
            pass(1);
        };
        // SAFETY: the entry holds a function for commands.
        unsafe { observe(place, Box::new(observer)) }.unwrap();
        let table = [number as *const () as u64; 5];
        let command = [table.as_ptr() as u64];
        // SAFETY: the entry holds the replacement, and the command has the functions that it asks for.
        let result = unsafe {
            let run = std::mem::transmute::<*const (), Handler>(ENTRY.load(SeqCst) as _);
            run(0, command.as_ptr() as u64, 0, 0)
        };
        assert_eq!(
            (PATH.load(SeqCst), result),
            (123, 7),
            "the observer, the other mod, the game"
        );
    }
}
