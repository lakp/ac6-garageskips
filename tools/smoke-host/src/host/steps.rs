//! Makes steps of menus like the game.

use super::nothing;

std::arch::global_asm!(
// extern "system" fn(function, out): makes a step, and code that calls it like the game's.
".p2align 4",
".globl create_step",
".seh_proc create_step",
"create_step:",
"sub rsp, 0x28",
".seh_stackalloc 0x28",
".seh_endprologue",
"call {on_create}",
"add rsp, 0x28",
"ret",
".seh_endproc",
".globl create_site",
"create_site:",
".byte 0x48, 0x83, 0xC1, 0x10, 0x48, 0x8D, 0x54, 0x24, 0x60",
"call create_step",
".byte 0x4C, 0x8B, 0xF0, 0x48, 0x8B, 0x7B, 0x50, 0x48, 0x3B, 0x38, 0xC3",
    on_create = sym on_create,
);

unsafe extern "system" {
    fn create_step(function: *const u64, out: *mut u64) -> *mut u64;
    pub fn create_site();
}

#[inline(never)]
extern "system" fn on_create(_: *const u64, out: *mut u64) -> *mut u64 {
    // SAFETY: only called with the word below.
    unsafe { out.write(77) };
    out
}

/// The functions of a stored function.
static CALLABLE: [extern "system" fn(); 4] = [nothing; 4];

pub fn make_step() {
    let mut out = 0;
    let callable = [CALLABLE.as_ptr() as u64, 41, 7, 8, 9];
    let mut function = [0u64; 8];
    function[7] = callable.as_ptr() as u64;
    // SAFETY: a stored function with the layout of the game's.
    unsafe { assert_eq!(create_step(function.as_ptr(), &mut out), &raw mut out) };
    assert_eq!(out, 77, "the step must be passed on");
}
