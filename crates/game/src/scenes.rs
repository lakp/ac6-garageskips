//! The game's player for real-time scenes, `CSRemo`.

use crate::locate::{Lead, Section, Site};
use crate::module::GameModule;
use crate::process::Process;
use garageskips_core::memory::Memory;
use garageskips_core::scenes::Scene;
use std::sync::atomic::{AtomicI32, Ordering};

/// Where the pointer to the player for scenes is.
pub const SCENE_PLAYER: &str = "ScenePlayer";
/// Skips the scene that is playing.
pub const SKIP_SCENE: &str = "SkipScene";
/// Where the pointer to the object with the screen's fades is, and the function that sets one of them.
pub const FADES: &str = "Fades";
pub const SET_FADE: &str = "SetFade";
pub const SITES: [Site; 3] = [
    // Where the key for it skips a scene and closes its window.
    Site {
        pattern: "48 8D 54 24 50 48 8B 0D ?? ?? ?? ?? E8 ?? ?? ?? ?? 45 33 C0 41 8D 50 02 48 8D 4C 24 50 E8",
        leads: &[Lead {
            name: SCENE_PLAYER,
            operand: Some(8),
            to: Section::Data,
        }],
    },
    // What that leads to. It looks for the scene, and whether the player may skip it.
    Site {
        pattern: "40 57 48 83 EC 30 48 C7 44 24 20 FE FF FF FF 48 89 5C 24 48 48 89 74 24 50 41 0F B6 D8 48 8B F9 \
                  48 83 B9 B8 00 00 00 00 74 ?? 48 8B 81 B0 00 00 00 48 8B 00 48 8B 70 10 48 85 F6 74 ?? 48 8D 44 24 40 \
                  48 89 44 24 58 8B 02 89 44 24 40 48 8D 54 24 40 48 8B CE E8 ?? ?? ?? ?? 84 C0 75 04 84 DB 74",
        leads: &[Lead {
            name: SKIP_SCENE,
            operand: None,
            to: Section::Code,
        }],
    },
    // Where the player for scenes clears its fade while a scene is on the screen.
    Site {
        pattern: "48 8B 0D ?? ?? ?? ?? 4C 8D 44 24 58 BA 03 00 00 00 E8 ?? ?? ?? ?? F7 87 50 01 00 00 00 02 00 00",
        leads: &[
            Lead {
                name: FADES,
                operand: Some(3),
                to: Section::Data,
            },
            Lead {
                name: SET_FADE,
                operand: Some(18),
                to: Section::Code,
            },
        ],
    },
];

/// `bool (CSRemoMan*, const int* number, bool force)`: asks for the scene to be skipped. -1 means whichever is playing. Without
/// `force` nothing happens if the scene is one that the player may not skip. The result is always false.
type Skip = unsafe extern "system" fn(u64, *const i32, bool) -> bool;
/// `void (CSFade*, int which, const float color[4])`: sets a fade to a color at once.
type SetFade = unsafe extern "system" fn(u64, i32, *const [f32; 4]);

/// In `CSRemo`: its manager, `CSRemoMan`, which has the scenes that are playing in a linked list, and flags.
const MANAGER: u64 = 0x08;
const LIST: u64 = 0xB0;
const COUNT: u64 = 0xB8;
const FLAGS: u64 = 0x150;
const PLAYING: i32 = 1;
const ON_SCREEN: i32 = 2;
const SKIPPED: i32 = 0x1000;
/// In a node of the list: the scene. In that: its number.
const SCENE: u64 = 0x10;
const NUMBER: u64 = 0xB8;

/// The addresses that [`SITES`] lead to.
#[derive(Clone, Copy, Debug)]
pub struct Parts {
    pub player: u64,
    pub skip: u64,
    pub fades: u64,
    pub set_fade: u64,
}

#[derive(Clone, Debug)]
pub struct Player {
    module: GameModule,
    /// Where the game keeps the pointers to `CSRemo` and the fades.
    slot: u64,
    fades: u64,
    skip: Skip,
    set_fade: SetFade,
}

impl Player {
    /// # Safety
    /// The parts must be what their patterns found.
    pub unsafe fn new(module: &GameModule, parts: Parts) -> Self {
        // SAFETY: the caller vouches for the functions.
        let (skip, set_fade) = unsafe {
            (
                std::mem::transmute::<u64, Skip>(parts.skip),
                std::mem::transmute::<u64, SetFade>(parts.set_fade),
            )
        };
        Self {
            module: module.clone(),
            slot: parts.player,
            fades: parts.fades,
            skip,
            set_fade,
        }
    }

    fn manager(&self) -> Option<u64> {
        self.object(Process.ptr(self.slot)? + MANAGER)
    }

    /// The scene that is playing.
    pub fn scene(&self) -> Option<Scene> {
        let manager = self.manager()?;
        let flags = Process.i32(manager + FLAGS)?;
        if flags & PLAYING == 0 || Process.u64(manager + COUNT)? == 0 {
            return None;
        }
        let node = Process.ptr(Process.ptr(manager + LIST)?)?;
        let scene = self.object(node + SCENE)?;
        Some(Scene {
            // It is 0 until the scene knows what it is.
            number: Process.i32(scene + NUMBER).filter(|number| *number > 0)?,
            on_screen: flags & ON_SCREEN != 0,
            skipped: flags & SKIPPED != 0,
        })
    }

    /// The object that a pointer leads to, if it has a class of the game's.
    fn object(&self, pointer: u64) -> Option<u64> {
        let object = Process.ptr(pointer)?;
        self.module.contains(Process.ptr(object)?).then_some(object)
    }

    /// Has the game end what is playing, whether the player may skip it or not. Returns whether there is anything.
    ///
    /// While a scene is getting ready, the game covers the screen, and takes that for the black that it fades to before
    /// it ends a scene. So the scene never appears.
    ///
    /// # Safety
    /// Has to be called on the game's thread.
    pub unsafe fn end(&self) -> bool {
        let Some(manager) = self.manager() else { return false };
        // SAFETY: the game's own object, which was there a moment ago. Its own function for skipping sets the same flag, but
        // only once the scene is on the screen.
        let flags = unsafe { AtomicI32::from_ptr((manager + FLAGS) as *mut i32) }.fetch_or(SKIPPED, Ordering::Relaxed);
        if flags & ON_SCREEN != 0 {
            // SAFETY: the caller vouches for the thread.
            unsafe { self.darken() };
        }
        true
    }

    /// Asks the game to skip what is playing, which it does only if the player may. Returns whether it set the flag for that.
    /// It has another way too, which cannot be told from a refusal here.
    ///
    /// # Safety
    /// Has to be called on the game's thread, while a scene is on the screen.
    pub unsafe fn ask(&self) -> bool {
        const ANY: i32 = -1;
        let Some(manager) = self.manager() else { return false };
        // SAFETY: the game's own object, which was there a moment ago, and the caller vouches for the thread.
        unsafe { (self.skip)(manager, &ANY, false) };
        let agreed = Process.i32(manager + FLAGS).is_some_and(|flags| flags & SKIPPED != 0);
        if agreed {
            // SAFETY: the same.
            unsafe { self.darken() };
        }
        agreed
    }

    /// Makes the screen black. The game would fade to that before it ends a scene, and now ends it the next time it looks.
    ///
    /// # Safety
    /// Has to be called on the game's thread.
    unsafe fn darken(&self) {
        const SCENES: i32 = 3;
        const BLACK: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
        if let Some(fades) = Process.ptr(self.fades) {
            // SAFETY: the game's own object, and the caller vouches for the thread.
            unsafe { (self.set_fade)(fades, SCENES, &BLACK) };
        }
    }
}
