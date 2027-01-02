//! Observes the game's menu windows and popups, and keeps some from opening. Every open one is a step that the game runs once per frame.

use crate::hook;
use crate::locate::{Lead, Section, Site};
use crate::process::Process;
use garageskips_core::memory::Memory;
use garageskips_core::skips::Opening;
use garageskips_core::sync::lock;
use garageskips_core::windows::{Change, Windows};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Mutex, OnceLock};

/// Runs a menu step that consists of an open window.
pub const RUN_WINDOW: &str = "RunWindow";
pub const SITE: Site = Site {
    pattern: "4C 89 44 24 18 55 53 56 57 41 54 41 56 41 57 48 8B EC 48 83 EC 50 48 C7 45 D0 FE FF FF FF \
                  49 8B F0 4C 8B E2 48 8B F9 48 83 B9 30 01 00 00 00 0F 85 ?? ?? ?? ?? 48 83 B9 A8 00 00 00 00",
    leads: &[Lead {
        name: RUN_WINDOW,
        operand: None,
        to: Section::Code,
    }],
};

/// `u64* (Step*, u64* status, Clock*)`: does one frame's work.
type Run = unsafe extern "system" fn(u64, *mut u64, u64, u64) -> u64;

/// In a step: the parent of its window, the name of the window's graphics, and the window while that is open.
const PARENT: u64 = 0x50;
const NAME: u64 = 0x60;
const WINDOW: u64 = 0x130;
/// What makes the window. For a tutorial or an unlock message, it has the row at the second place.
const MAKER: u64 = 0xA8;
const ROW: u64 = 0x08;
/// For a reward popup, it has the kind of the reward there.
const REWARD: u64 = 0x48;
/// The status of a step whose window the player has confirmed, or that is over.
const DONE: u64 = 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Opened {
        name: String,
        step: u64,
        window: u64,
        parent: u64,
    },
    /// With the status that the step ended with.
    Closed { step: u64, status: u64 },
}

/// What the mod does with the windows. Everything is called on the game's thread.
pub trait Handler: Send {
    /// Called several times in each frame.
    fn frame(&mut self);
    /// Whether a window is not to open. Its step then ends right away, as if the window had been confirmed.
    fn refuses(&mut self, opening: &Opening<'_>) -> bool;
    /// Called for each window that has opened or closed.
    fn changed(&mut self, event: &Event);
}

struct Hook {
    original: Run,
    state: Mutex<State>,
}

struct State {
    open: Windows,
    handler: Box<dyn Handler>,
}

static HOOK: OnceLock<Hook> = OnceLock::new();

/// Hands the game's windows to `handler`.
///
/// # Safety
/// `address` must be that of the function that runs window steps.
pub unsafe fn handle(address: u64, handler: Box<dyn Handler>) -> Result<(), String> {
    let prepare = |original| {
        // SAFETY: the original has this signature, with one parameter less.
        let original = unsafe { std::mem::transmute::<*const (), Run>(original) };
        let open = Windows::default();
        let state = Mutex::new(State { open, handler });
        let _ = HOOK.set(Hook { original, state });
    };
    // SAFETY: the caller vouches for the function.
    unsafe { hook::install(address, replacement as *const (), prepare) }
}

unsafe extern "system" fn replacement(step: u64, status: *mut u64, clock: u64, a4: u64) -> u64 {
    let Some(hook) = HOOK.get() else { return 0 };
    // Not locked while the original runs, which may run other windows.
    if catch_unwind(AssertUnwindSafe(|| lock(&hook.state).refuses(step))).unwrap_or(false) {
        // SAFETY: the original would write it there, and return where that is.
        unsafe { status.write(DONE) };
        return status as u64;
    }
    // SAFETY: the game's own arguments.
    let result = unsafe { (hook.original)(step, status, clock, a4) };
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if let Some(status) = Process.u64(status as u64) {
            lock(&hook.state).ran(step, status);
        }
    }));
    result
}

impl State {
    /// Whether the window of this step is yet to open, and is not to.
    fn refuses(&mut self, step: u64) -> bool {
        self.handler.frame();
        // SAFETY: the game passes a step, which is larger than this. Open windows come by in every frame, so they are
        // not read the slow way.
        let window = unsafe { ((step + WINDOW) as *const u64).read_volatile() };
        if window != 0 {
            return false;
        }
        let name = name(step);
        let maker = Process.ptr(step + MAKER);
        let reward = maker.filter(|_| name == "02_GotReward");
        self.handler.refuses(&Opening {
            name: &name,
            parent: Process.u64(step + PARENT).unwrap_or_default(),
            row: maker.and_then(|maker| Process.i32(maker + ROW)),
            reward: reward.and_then(|maker| Process.i32(maker + REWARD)),
        })
    }

    /// Notices whether the window of this step has opened or closed.
    fn ran(&mut self, step: u64, status: u64) {
        // The step is not touched once it is done: it can be gone then.
        let window = is_running(status).then(|| Process.ptr(step + WINDOW)).flatten();
        match (self.open.ran(step, window.is_some()), window) {
            (Some(Change::Opened), Some(window)) => self.handler.changed(&Event::Opened {
                name: name(step),
                step,
                window,
                parent: Process.u64(step + PARENT).unwrap_or_default(),
            }),
            (Some(Change::Closed), _) => self.handler.changed(&Event::Closed { step, status }),
            _ => {}
        }
    }
}

/// A status is a state and a value. While a step is running these are 1 and 0.
fn is_running(status: u64) -> bool {
    matches!((status as u32, (status >> 32) as u32), (1, 0) | (0, 1))
}

/// Name of the file with the graphics of a step's window.
fn name(step: u64) -> String {
    const LONGEST: u64 = 64;
    let Some(name) = Process.ptr(step + NAME) else {
        return "?".into();
    };
    let characters = (0..LONGEST)
        .map_while(|i| Process.bytes(name + 2 * i, 2))
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|c| *c != 0);
    char::decode_utf16(characters)
        .map(|c| c.ok().filter(char::is_ascii_graphic).unwrap_or('?'))
        .collect()
}
