//! The game's sound at the start of a mission, in `CSSound`.

use crate::hook;
use crate::locate::{Lead, Section, Site};
use crate::process::Process;
use garageskips_core::memory::Memory;
use garageskips_core::sound::{Early, Volume};
use garageskips_core::sync::lock;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

/// Where the pointer to `CSSound` is, and the function that sets its volume.
pub const SOUND: &str = "Sound";
pub const SET_VOLUME: &str = "SetVolume";
/// The longest that the sound waits for a scene, in seconds.
pub const SCENE_WAIT: &str = "SceneWait";
pub const SITES: [Site; 2] = [
    // Where the game keeps the volume at 0 and the screen black while it is not ready to show the world.
    Site {
        pattern: "4C 39 2D ?? ?? ?? ?? 75 27 48 8D 0D ?? ?? ?? ?? E8 ?? ?? ?? ?? 4C 8B C8 4C 8D 05 ?? ?? ?? ?? \
                  BA B4 00 00 00 48 8D 0D ?? ?? ?? ?? E8 ?? ?? ?? ?? F3 0F 10 0D ?? ?? ?? ?? 0F 28 C7 E8 ?? ?? ?? ?? \
                  BA 08 00 00 00",
        leads: &[
            Lead {
                name: SOUND,
                operand: Some(3),
                to: Section::Data,
            },
            Lead {
                name: SET_VOLUME,
                operand: Some(60),
                to: Section::Code,
            },
        ],
    },
    // Where it counts how long it has waited for a scene, in `WAITED`.
    Site {
        pattern: "F3 0F 10 8B BC 3F 00 00 F3 0F 10 05 ?? ?? ?? ?? 0F 2F C1 76 ?? F3 0F 58 CE F3 0F 11 8B BC 3F 00 00",
        leads: &[Lead {
            name: SCENE_WAIT,
            operand: Some(12),
            to: Section::Data,
        }],
    },
];

/// In `CSSound`: whether some of the sound is held back until the world or a scene appears, and for how many seconds it
/// has been.
const WAITING: u64 = 0x3FBA;
const WAITED: u64 = 0x3FBC;

/// `void (float volume, float seconds)`: fades the volume to this one, in this time.
type SetVolume = unsafe extern "system" fn(f32, f32);

struct Hook {
    original: SetVolume,
    start: Instant,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    early: Early,
    /// How long the game took, until it is asked for.
    took: Option<u64>,
}

static HOOK: OnceLock<Hook> = OnceLock::new();

/// The addresses that [`SITES`] lead to.
#[derive(Clone, Copy, Debug)]
pub struct Parts {
    pub sound: u64,
    pub set_volume: u64,
    pub scene_wait: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct Sound {
    /// Where the game keeps the pointer to `CSSound`, and the longest wait.
    slot: u64,
    longest: u64,
}

impl Sound {
    /// Follows the volume that the game sets from now on.
    ///
    /// # Safety
    /// The parts must be what their patterns found.
    pub unsafe fn follow(parts: Parts) -> Result<Self, String> {
        let prepare = |original| {
            // SAFETY: the original has this signature.
            let original = unsafe { std::mem::transmute::<*const (), SetVolume>(original) };
            let _ = HOOK.set(Hook {
                original,
                start: Instant::now(),
                state: Mutex::default(),
            });
        };
        // SAFETY: the caller vouches for the function.
        unsafe { hook::install(parts.set_volume, replacement as *const (), prepare) }?;
        Ok(Self {
            slot: parts.sound,
            longest: parts.scene_wait,
        })
    }

    /// Turns the sound on before the world appears, for when there is no scene to wait for. Returns how long the game had
    /// held some of it back, in seconds, if it did.
    ///
    /// # Safety
    /// Has to be called on the game's thread.
    pub unsafe fn start_early(&self) -> Option<f32> {
        if let Some(hook) = HOOK.get() {
            lock(&hook.state).early.start(hook.now());
        }
        let sound = Process.ptr(self.slot)?;
        if Process.u8(sound + WAITING)? != 1 {
            return None;
        }
        let waited = f32::from_bits(Process.i32(sound + WAITED)? as u32);
        let longest = Process.i32(self.longest)?;
        // SAFETY: the game's own object, and the caller vouches for the thread. This is the time after which the game goes
        // on by itself.
        unsafe { Process.write(sound + WAITED, &longest.to_le_bytes()) }.then_some(waited)
    }

    /// How many milliseconds after that the game turned the sound on itself. Returned once.
    pub fn took(&self) -> Option<u64> {
        lock(&HOOK.get()?.state).took.take()
    }
}

impl Hook {
    /// In milliseconds.
    fn now(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }
}

unsafe extern "system" fn replacement(volume: f32, seconds: f32) {
    /// Short enough for the first word, and no sudden noise.
    const SOON: f32 = 0.05;
    let Some(hook) = HOOK.get() else { return };
    let action = {
        let mut state = lock(&hook.state);
        let (action, took) = state.early.set(volume, hook.now());
        state.took = took.or(state.took);
        action
    };
    // SAFETY: the game's own arguments, or others that mean as much to it.
    match action {
        Volume::AsTheGame => unsafe { (hook.original)(volume, seconds) },
        Volume::TurnOn => unsafe { (hook.original)(1.0, SOON) },
        Volume::Leave => {}
    }
}
