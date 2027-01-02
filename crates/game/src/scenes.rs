//! The game's player for real-time scenes, `CSRemo`.

use crate::locate::{Lead, Section, Site};
use crate::module::GameModule;
use crate::process::Process;
use garageskips_core::memory::Memory;
use garageskips_core::scenes::Scene;

/// Where the pointer to the player for scenes is.
pub const SCENE_PLAYER: &str = "ScenePlayer";
/// Asks that player to skip the scene, for the key that does it.
pub const SKIP_SCENE: &str = "SkipScene";
/// The one place that skips a scene and then closes the window with the key.
pub const SITE: Site = Site {
    pattern: "48 8D 54 24 50 48 8B 0D ?? ?? ?? ?? E8 ?? ?? ?? ?? 45 33 C0 41 8D 50 02 48 8D 4C 24 50 E8",
    leads: &[
        Lead {
            name: SCENE_PLAYER,
            operand: Some(8),
            to: Section::Data,
        },
        Lead {
            name: SKIP_SCENE,
            operand: Some(13),
            to: Section::Code,
        },
    ],
};

/// `bool (CSRemo*, const int* number)`: asks for the scene to be skipped, as the key for it does. The game refuses if the
/// scene is not to be skipped. -1 means whichever is playing.
type Skip = unsafe extern "system" fn(u64, *const i32) -> bool;

/// In `CSRemo`: its manager, which has the scenes that are playing in a linked list, and flags.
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

#[derive(Clone, Debug)]
pub struct Player {
    module: GameModule,
    /// Where the game keeps the pointer to `CSRemo`.
    slot: u64,
    skip: Skip,
}

impl Player {
    /// # Safety
    /// `skip` must be the address of the function that asks for a scene to be skipped.
    pub unsafe fn new(module: &GameModule, slot: u64, skip: u64) -> Self {
        Self {
            module: module.clone(),
            slot,
            // SAFETY: the caller vouches for the function.
            skip: unsafe { std::mem::transmute::<u64, Skip>(skip) },
        }
    }

    /// The scene that is playing.
    pub fn scene(&self) -> Option<Scene> {
        let manager = self.object(Process.ptr(self.slot)? + MANAGER)?;
        let flags = Process.i32(manager + FLAGS)?;
        if flags & PLAYING == 0 || Process.u64(manager + COUNT)? == 0 {
            return None;
        }
        let node = Process.ptr(Process.ptr(manager + LIST)?)?;
        let scene = self.object(node + SCENE)?;
        Some(Scene {
            number: Process.i32(scene + NUMBER)?,
            on_screen: flags & ON_SCREEN != 0,
            skipped: flags & SKIPPED != 0,
        })
    }

    /// The object that a pointer leads to, if it has a class of the game's.
    fn object(&self, pointer: u64) -> Option<u64> {
        let object = Process.ptr(pointer)?;
        self.module.contains(Process.ptr(object)?).then_some(object)
    }

    /// Asks the game to skip what is playing, and returns whether it will.
    ///
    /// # Safety
    /// Has to be called on the game's thread, while a scene is playing.
    pub unsafe fn skip(&self) -> bool {
        const ANY: i32 = -1;
        // SAFETY: the game's own object, which was there a moment ago, and the caller vouches for the thread.
        Process
            .ptr(self.slot)
            .is_some_and(|player| unsafe { (self.skip)(player, &ANY) })
    }
}
