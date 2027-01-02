//! Observes the game's menu windows and popups, and keeps some from opening. Every open one is a step that the game runs once per frame.

use crate::hook;
use crate::process::Process;
use garageskips_core::memory::Memory;
use garageskips_core::skips::Opening;
use garageskips_core::windows::{Change, Windows};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Mutex, OnceLock, PoisonError};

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

/// Tells whether a window is not to open.
pub type Guard = Box<dyn Fn(&Opening<'_>) -> bool + Send + Sync>;

/// Called on the game's thread, several times in each frame.
pub type Tick = Box<dyn Fn() + Send + Sync>;

struct Hook {
    original: Run,
    tick: Tick,
    guard: Guard,
    observer: Box<dyn Fn(Event) + Send + Sync>,
}

static HOOK: OnceLock<Hook> = OnceLock::new();
static OPEN: Mutex<Windows> = Mutex::new(Windows::new());

/// Calls `observer`, on the game's thread, for each window that opens or closes. Before one opens, `guard` can have
/// its step end right away, as if the window had been confirmed.
///
/// # Safety
/// `address` must be that of the function that runs window steps.
pub unsafe fn observe(
    address: u64,
    tick: Tick,
    guard: Guard,
    observer: impl Fn(Event) + Send + Sync + 'static,
) -> Result<(), String> {
    let prepare = |original| {
        // SAFETY: the original has this signature, with one parameter less.
        let original = unsafe { std::mem::transmute::<*const (), Run>(original) };
        let observer = Box::new(observer);
        let _ = HOOK.set(Hook {
            original,
            tick,
            guard,
            observer,
        });
    };
    // SAFETY: the caller vouches for the function.
    unsafe { hook::install(address, replacement as *const (), prepare) }
}

unsafe extern "system" fn replacement(step: u64, status: *mut u64, clock: u64, a4: u64) -> u64 {
    let Some(hook) = HOOK.get() else { return 0 };
    let _ = catch_unwind(AssertUnwindSafe(|| (hook.tick)()));
    if catch_unwind(AssertUnwindSafe(|| hook.refuses(step))).unwrap_or(false) {
        // SAFETY: the original would write it there, and return where that is.
        unsafe { status.write(DONE) };
        return status as u64;
    }
    // SAFETY: the game's own arguments.
    let result = unsafe { (hook.original)(step, status, clock, a4) };
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let Some(status) = Process.u64(status as u64) else {
            return;
        };
        // The step is not touched once it is done: it can be gone then.
        let window = is_running(status).then(|| Process.ptr(step + WINDOW)).flatten();
        // Released before the observer runs, which may take a while.
        let change = OPEN
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .ran(step, window.is_some());
        match (change, window) {
            (Some(Change::Opened), Some(window)) => (hook.observer)(Event::Opened {
                name: name(step),
                step,
                window,
                parent: Process.u64(step + PARENT).unwrap_or_default(),
            }),
            (Some(Change::Closed), _) => (hook.observer)(Event::Closed { step, status }),
            _ => {}
        }
    }));
    result
}

impl Hook {
    /// Whether the window of this step is yet to open, and is not to.
    fn refuses(&self, step: u64) -> bool {
        // SAFETY: the game passes a step, which is larger than this. Open windows come by in every frame, so they are
        // not read the slow way.
        let window = unsafe { ((step + WINDOW) as *const u64).read_volatile() };
        if window != 0 {
            return false;
        }
        let name = name(step);
        let maker = Process.ptr(step + MAKER);
        let reward = maker.filter(|_| name == "02_GotReward");
        (self.guard)(&Opening {
            name: &name,
            parent: Process.u64(step + PARENT).unwrap_or_default(),
            row: maker.and_then(|maker| Process.i32(maker + ROW)),
            reward: reward.and_then(|maker| Process.i32(maker + REWARD)),
        })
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
