//! Plays scenes like the game.

use super::commands::COMMAND;
use super::windows::{EQUIP, WINDOW, run_window};
use std::hint::black_box;
use std::ptr::{addr_of, addr_of_mut};
use std::thread::sleep;
use std::time::Duration;

std::arch::global_asm!(
// Where the game skips a scene for the key that does it. Nothing runs this.
".p2align 4",
".globl skip_site",
"skip_site:",
".byte 0x48, 0x8D, 0x54, 0x24, 0x50, 0x48, 0x8B, 0x0D",
".long {scenes} - . - 4",
"call skip_scene",
".byte 0x45, 0x33, 0xC0, 0x41, 0x8D, 0x50, 0x02, 0x48, 0x8D, 0x4C, 0x24, 0x50",
"call create_step",
"ret",
// extern "system" fn(manager, number, force): what that leads to.
".p2align 4",
".globl skip_scene",
".seh_proc skip_scene",
"skip_scene:",
".byte 0x40, 0x57", // push rdi
".seh_pushreg rdi",
"sub rsp, 0x30",
".seh_stackalloc 0x30",
".seh_endprologue",
"mov qword ptr [rsp + 0x20], -2",
"mov [rsp + 0x48], rbx",
"mov [rsp + 0x50], rsi",
".byte 0x41, 0x0F, 0xB6, 0xD8, 0x48, 0x8B, 0xF9",       // movzx ebx, r8b; mov rdi, rcx
".byte 0x48, 0x83, 0xB9, 0xB8, 0, 0, 0, 0, 0x74, 0x40", // is there a scene?
".byte 0x48, 0x8B, 0x81, 0xB0, 0, 0, 0, 0x48, 0x8B, 0x00, 0x48, 0x8B, 0x70, 0x10",
".byte 0x48, 0x85, 0xF6, 0x74, 0x2D",
".byte 0x48, 0x8D, 0x44, 0x24, 0x40, 0x48, 0x89, 0x44, 0x24, 0x58, 0x8B, 0x02, 0x89, 0x44, 0x24, 0x40",
".byte 0x48, 0x8D, 0x54, 0x24, 0x40, 0x48, 0x8B, 0xCE",
"call {on_may_skip}",
".byte 0x84, 0xC0, 0x75, 0x04, 0x84, 0xDB, 0x74, 0x07", // if it may not, and that is not forced
"or dword ptr [rdi + 0x150], 0x1000",
"xor eax, eax",
"mov rbx, [rsp + 0x48]",
"mov rsi, [rsp + 0x50]",
"add rsp, 0x30",
"pop rdi",
"ret",
".seh_endproc",
// Where the game clears the fade of a scene. Nothing runs this.
".p2align 4",
".globl fade_site",
"fade_site:",
".byte 0x48, 0x8B, 0x0D",
".long {fades} - . - 4",
".byte 0x4C, 0x8D, 0x44, 0x24, 0x58, 0xBA, 3, 0, 0, 0",
"call {on_fade}",
".byte 0xF7, 0x87, 0x50, 0x01, 0, 0, 0, 0x02, 0, 0",
"ret",
    on_may_skip = sym on_may_skip,
    on_fade = sym on_fade,
    scenes = sym SCENES,
    fades = sym FADES,
);

unsafe extern "system" {
    pub fn skip_site();
    pub fn fade_site();
}

/// The pointer to the player for scenes.
static mut SCENES: u64 = 0;
const FLAGS: usize = 0x150 / 8;
const SKIPPED: u64 = 0x1000;

/// In a scene: whether the player may not skip it.
const FIXED: usize = 0x130 / 8;

extern "system" fn on_may_skip(scene: *const u64, number: *const i32) -> bool {
    // SAFETY: only called with the scene below.
    unsafe {
        assert_eq!(*number, -1);
        scene.add(FIXED).read_volatile() == 0
    }
}

/// The pointer to the fades, and how dark the one for scenes is.
static mut FADES: u64 = 0;
static mut FADE: f32 = 0.0;

extern "system" fn on_fade(_: *const u64, which: i32, color: *const [f32; 4]) {
    assert_eq!(which, 3, "the fade for scenes");
    // SAFETY: only called on the thread that runs windows.
    unsafe { FADE = (*color)[3] };
}

/// What became of a scene.
#[derive(Debug, PartialEq, Eq)]
pub enum Played {
    /// It was over before anything of it could be seen.
    Never,
    /// It was on the screen for so many frames.
    For(u32),
    ToTheEnd,
}

/// Plays a scene while a window is open: for `ready` frames it gets ready, and for 55 it is on the screen. Like the game,
/// this covers the screen first, and ends a scene that is to be skipped once the screen is black. The player may not skip
/// one that is `fixed`.
pub fn play(number: u64, fixed: bool, ready: u32) -> Played {
    const LENGTH: u32 = 55;
    const ACTIVE: u64 = 1;
    const ON_SCREEN: u64 = 2;
    let class = addr_of!(COMMAND) as u64;
    let mut scene = [0u64; 64];
    scene[0] = class;
    scene[0xB8 / 8] = number;
    scene[FIXED] = fixed.into();
    let node = [0, 0, scene.as_ptr() as u64];
    let head = [node.as_ptr() as u64];
    let mut manager = [0u64; 64];
    manager[0] = class;
    manager[0xB0 / 8] = head.as_ptr() as u64;
    manager[0xB8 / 8] = 1;
    manager[FLAGS] = ACTIVE;
    let manager = manager.as_mut_ptr();
    let player = [class, manager as u64];
    let mut step = [0u64; 64];
    step[1] = 1000;
    step[0x60 / 8] = black_box(&EQUIP).as_ptr() as u64;
    let (mut status, clock) = (0, [0u64; 8]);
    let mut played = Played::ToTheEnd;
    // SAFETY: the DLL reads these on this thread, inside `run_window`, and they live until the pointer is gone.
    unsafe {
        let (flags, fade) = (manager.add(FLAGS), addr_of_mut!(FADE));
        fade.write_volatile(1.0);
        addr_of_mut!(FADES).write_volatile(addr_of!(WINDOW) as u64);
        addr_of_mut!(SCENES).write_volatile(black_box(&player).as_ptr() as u64);
        for frame in 0..ready + LENGTH {
            if let Some(seen) = frame.checked_sub(ready) {
                let skipped = flags.read_volatile() & SKIPPED != 0;
                if skipped && fade.read_volatile() >= 1.0 {
                    played = if seen == 0 { Played::Never } else { Played::For(seen) };
                    break;
                }
                flags.write_volatile(flags.read_volatile() | ON_SCREEN);
                fade.write_volatile(0.0);
            }
            run_window(step.as_mut_ptr(), &mut status, clock.as_ptr());
            sleep(Duration::from_millis(20));
        }
        addr_of_mut!(SCENES).write_volatile(0);
        black_box((&scene, &node, &head));
    }
    played
}
