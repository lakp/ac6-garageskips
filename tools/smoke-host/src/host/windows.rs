//! Runs windows like the game.

use std::ptr::addr_of;
use std::thread::sleep;
use std::time::Duration;

// Starts with the instruction bytes that the pattern looks for, like the functions in the other files.
std::arch::global_asm!(
// extern "system" fn(step, status, clock): runs one frame of a window.
".p2align 4",
".globl run_window",
".seh_proc run_window",
"run_window:",
"mov [rsp + 0x18], r8",
"push rbp",
".seh_pushreg rbp",
"push rbx",
".seh_pushreg rbx",
"push rsi",
".seh_pushreg rsi",
"push rdi",
".seh_pushreg rdi",
"push r12",
".seh_pushreg r12",
"push r14",
".seh_pushreg r14",
"push r15",
".seh_pushreg r15",
".byte 0x48, 0x8B, 0xEC", // mov rbp, rsp
"sub rsp, 0x50",
".seh_stackalloc 0x50",
".seh_endprologue",
"mov qword ptr [rbp - 0x30], -2",
".byte 0x49, 0x8B, 0xF0, 0x4C, 0x8B, 0xE2, 0x48, 0x8B, 0xF9", // save the arguments
".byte 0x48, 0x83, 0xB9, 0x30, 0x01, 0, 0, 0",                // cmp qword ptr [rcx + 0x130], 0
".byte 0x0F, 0x85",                                           // jne 2f
".long 2f - . - 4",
".byte 0x48, 0x83, 0xB9, 0xA8, 0, 0, 0, 0", // cmp qword ptr [rcx + 0xa8], 0
"2:",
"call {on_run}",
"add rsp, 0x50",
"pop r15",
"pop r14",
"pop r12",
"pop rdi",
"pop rsi",
"pop rbx",
"pop rbp",
"ret",
".seh_endproc",
    on_run = sym on_run,
);

unsafe extern "system" {
    pub fn run_window(step: *const u64, status: *mut u64, clock: *const u64) -> *mut u64;
}

/// Each text is in the data as the game has it: two bytes for each character.
pub static REWARD: [u16; 13] = wide(b"02_GotReward\0");
pub static EQUIP: [u16; 9] = wide(b"02_Equip\0");
pub static MODAL: [u16; 18] = wide(b"02_Tutorial_Modal\0");
pub static TOAST: [u16; 18] = wide(b"02_Tutorial_Toast\0");
pub static LIST: [u16; 15] = wide(b"02_Mission_Top\0");
pub static MOVIE: [u16; 9] = wide(b"01_Movie\0");
pub static DATA_LOG: [u16; 17] = wide(b"02_ArchiveDialog\0");
pub static BRIEFING: [u16; 20] = wide(b"01_MovieForBriefing\0");

const fn wide<const N: usize>(text: &[u8; N]) -> [u16; N] {
    let mut out = [0; N];
    let mut i = 0;
    while i < N {
        out[i] = text[i] as u16;
        i += 1;
    }
    out
}

pub static WINDOW: [u64; 64] = [0; 64];

/// Words of a step: when it closes, what it does, and so on. Runs until the second word is 0.
#[inline(never)]
extern "system" fn on_run(step: *mut u64, status: *mut u64) -> *mut u64 {
    const RUNNING: u64 = 1;
    const DONE: u64 = 2;
    // SAFETY: only called with the steps below.
    unsafe {
        let left = step.add(1).read_volatile();
        step.add(1).write_volatile(left.saturating_sub(1));
        // The window opens in the first frame.
        step.add(0x130 / 8).write_volatile(addr_of!(WINDOW) as u64);
        status.write(if left > 0 { RUNNING } else { DONE });
    }
    status
}

/// Runs a window for three frames, and the one in which it closes. If it is `hidden`, it must not open.
pub fn show(name: &'static [u16], row: u64, parent: u64, hidden: bool) {
    show_kind(name, row, 0, parent, hidden);
}

/// The same for a popup that shows a kind of reward.
pub fn show_kind(name: &'static [u16], row: u64, kind: u64, parent: u64, hidden: bool) {
    let mut maker = [0, row, 0, 0, 0, 0, 0, 0, 0, 0];
    maker[0x48 / 8] = kind;
    let mut step = [0u64; 64];
    step[1] = 3;
    step[0x50 / 8] = parent;
    step[0x60 / 8] = name.as_ptr() as u64;
    step[0xA8 / 8] = maker.as_ptr() as u64;
    let mut status = 0;
    let mut seen = Vec::new();
    // ac6-roguelike reads the time of each frame.
    let clock = [0u64; 8];
    while seen.last() != Some(&2) && seen.len() < 9 {
        // SAFETY: a step as `on_run` expects it.
        let out = unsafe { run_window(step.as_mut_ptr(), &mut status, clock.as_ptr()) };
        assert_eq!(out, &raw mut status, "the result must be passed on");
        seen.push(status);
        sleep(Duration::from_millis(20)); // the time of a frame
    }
    // SAFETY: volatile, because the game's function writes to it.
    let window = unsafe { addr_of!(step[0x130 / 8]).read_volatile() };
    if hidden {
        assert_eq!((&seen[..], window), (&[2][..], 0), "row {row} must be hidden");
        return;
    }
    assert_eq!(seen, [1, 1, 1, 2], "row {row} must open");
    sleep(Duration::from_millis(900)); // objects are saved after a moment
}
