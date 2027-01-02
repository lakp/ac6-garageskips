//! Turns the sound on at the start of a mission like the game.

use super::scenes::play;
use std::ptr::{addr_of, addr_of_mut};

std::arch::global_asm!(
// Where the game keeps the volume at 0, and where it counts how long it has waited. Nothing runs these.
".p2align 4",
".globl volume_site",
"volume_site:",
".byte 0x4C, 0x39, 0x2D",
".long {sound} - . - 4",
".byte 0x75, 0x27, 0x48, 0x8D, 0x0D, 0, 0, 0, 0, 0xE8, 0, 0, 0, 0, 0x4C, 0x8B, 0xC8, 0x4C, 0x8D, 0x05, 0, 0, 0, 0",
".byte 0xBA, 0xB4, 0, 0, 0, 0x48, 0x8D, 0x0D, 0, 0, 0, 0, 0xE8, 0, 0, 0, 0, 0xF3, 0x0F, 0x10, 0x0D, 0, 0, 0, 0",
".byte 0x0F, 0x28, 0xC7",
"call set_volume",
".byte 0xBA, 8, 0, 0, 0",
".byte 0xF3, 0x0F, 0x10, 0x8B, 0xBC, 0x3F, 0, 0, 0xF3, 0x0F, 0x10, 0x05",
".long {longest} - . - 4",
".byte 0x0F, 0x2F, 0xC1, 0x76, 0x11, 0xF3, 0x0F, 0x58, 0xCE, 0xF3, 0x0F, 0x11, 0x8B, 0xBC, 0x3F, 0, 0",
"ret",
// extern "system" fn(volume, seconds): starts like the game's, which reads a pointer first.
".p2align 4",
".globl set_volume",
".seh_proc set_volume",
"set_volume:",
"sub rsp, 0x48",
".seh_stackalloc 0x48",
".seh_endprologue",
".byte 0x48, 0x8B, 0x0D",
".long {sound} - . - 4",
"call {on_volume}",
"add rsp, 0x48",
"ret",
".seh_endproc",
    on_volume = sym on_volume,
    sound = sym SOUND,
    longest = sym LONGEST_WAIT,
);

unsafe extern "system" {
    pub fn volume_site();
    fn set_volume(volume: f32, seconds: f32);
}

/// The pointer to the object for sound, which waits for a scene, and the volume that was set last.
static mut SOUND: u64 = 0;
static mut SOUND_OBJECT: [u32; 0x1000] = [0; 0x1000];
static LONGEST_WAIT: f32 = 2.5;
static mut VOLUME: f32 = -1.0;
const WAITING: usize = 0x3FB8 / 4;
const WAITED: usize = 0x3FBC / 4;

extern "system" fn on_volume(volume: f32, _: f32) {
    // SAFETY: only called on the thread that runs windows.
    unsafe { VOLUME = volume };
}

/// Starts a mission like the game, with a startup scene and the world still covered.
pub fn start_mission(hides: bool) {
    // SAFETY: there is only one thread that touches these.
    let (covered, waited, shown, next) = unsafe {
        let sound = addr_of_mut!(SOUND_OBJECT).cast::<u32>();
        sound.add(WAITING).write_volatile(0x1_0000);
        sound.add(WAITED).write_volatile(0.25f32.to_bits());
        addr_of_mut!(SOUND).write_volatile(sound as u64);
        play(200_010, false, 20);
        let volume = |set| {
            set_volume(set, 0.5);
            addr_of!(VOLUME).read_volatile()
        };
        let covered = [volume(0.0), volume(0.0)];
        let waited = f32::from_bits(sound.add(WAITED).read_volatile());
        (covered, waited, volume(1.0), volume(0.0))
    };
    let (early, wait) = if hides { (1.0, LONGEST_WAIT) } else { (0.0, 0.25) };
    assert_eq!(
        (covered, waited),
        ([early; 2], wait),
        "the sound before the world appears"
    );
    assert_eq!((shown, next), (1.0, 0.0), "the world, and the next loading screen");
}
