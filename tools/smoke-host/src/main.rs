//! Stands in for the game: contains code that matches the DLL's patterns, loads the DLL, and then opens windows
//! and runs commands for it to notice.

#[cfg(not(windows))]
fn main() {
    eprintln!("Windows only; run tools/smoke-test.sh");
}

#[cfg(windows)]
fn main() {
    host::main();
}

#[cfg(windows)]
mod host {
    use std::ffi::c_void;
    use std::hint::black_box;
    use std::ptr::{addr_of, addr_of_mut, null, null_mut};
    use std::thread::sleep;
    use std::time::Duration;

    // Each function starts with the instruction bytes that one pattern looks for.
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
        // extern "system" fn(item, announce): gives a part in the story. Only its start matters.
        ".p2align 4",
        ".globl give_fixed",
        ".seh_proc give_fixed",
        "give_fixed:",
        ".byte 0x40, 0x55", // push rbp
        ".seh_pushreg rbp",
        "push rsi",
        ".seh_pushreg rsi",
        "push rdi",
        ".seh_pushreg rdi",
        "sub rsp, 0x30",
        ".seh_stackalloc 0x30",
        ".seh_endprologue",
        "mov qword ptr [rsp + 0x20], -2",
        "mov [rsp + 0x50], rbx",
        ".byte 0x0F, 0xB6, 0xEA, 0x48, 0x8B, 0xF9, 0x32, 0xDB",
        ".byte 0x48, 0x8B, 0x05",
        ".long {data} - . - 4",
        ".byte 0x48, 0x8B, 0x70, 0x40, 0x48, 0x85, 0xF6, 0x0F, 0x84, 0, 0, 0, 0",
        "lea rax, [rsp + 0x60]",
        "mov rbx, [rsp + 0x50]",
        "add rsp, 0x30",
        "pop rdi",
        "pop rsi",
        "pop rbp",
        "ret",
        ".seh_endproc",
        // extern "system" fn(handler, command, context): runs a state machine's command.
        ".p2align 4",
        ".globl handle_command",
        ".seh_proc handle_command",
        "handle_command:",
        "push rsi",
        ".seh_pushreg rsi",
        "push rbx",
        ".seh_pushreg rbx",
        "sub rsp, 0x38",
        ".seh_stackalloc 0x38",
        ".seh_endprologue",
        "mov rbx, rdx",
        ".byte 0x48, 0x8B, 0x02, 0x48, 0x8B, 0xCA, 0xFF, 0x50, 0x10", // the command's number
        ".byte 0x48, 0x63, 0xF0, 0x81, 0xFE, 0x03, 0x01, 0x00, 0x00", // cmp esi, 0x103
        "mov ecx, esi",
        "call {on_command}",
        "add rsp, 0x38",
        "pop rbx",
        "pop rsi",
        "ret",
        "call give_fixed",
        ".seh_endproc",
        // Where ac6-roguelike looks for the function that makes popups. Nothing runs this.
        ".p2align 4",
        ".byte 0x48, 0x8D, 0x54, 0x24, 0x30, 0x48, 0x8B, 0x4B, 0x08",
        "call give_fixed",
        ".byte 0x4C, 0x8D, 0x44, 0x24, 0x30, 0x48, 0x8B, 0x13, 0x48, 0x8B, 0xCF",
        "call create_step",
        "ret",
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
        // Where the game clears the fade of a scene, and where it stops a movie. Nothing runs these.
        ".p2align 4",
        ".globl fade_site",
        "fade_site:",
        ".byte 0x48, 0x8B, 0x0D",
        ".long {fades} - . - 4",
        ".byte 0x4C, 0x8D, 0x44, 0x24, 0x58, 0xBA, 3, 0, 0, 0",
        "call {on_fade}",
        ".byte 0xF7, 0x87, 0x50, 0x01, 0, 0, 0, 0x02, 0, 0",
        "ret",
        ".globl movie_site",
        "movie_site:",
        ".byte 0x48, 0x8B, 0x0D",
        ".long {movies} - . - 4",
        ".byte 0x33, 0xD2",
        "call {on_stop}",
        ".byte 0x90, 0x48, 0x8B, 0xB7, 0xD0, 0, 0, 0, 0x48, 0x85, 0xF6",
        "ret",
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
        on_run = sym on_run,
        on_create = sym on_create,
        on_command = sym on_command,
        on_may_skip = sym on_may_skip,
        on_fade = sym on_fade,
        on_stop = sym on_stop,
        scenes = sym SCENES,
        fades = sym FADES,
        movies = sym MOVIES,
        data = sym GAME_DATA,
    );

    unsafe extern "system" {
        fn run_window(step: *const u64, status: *mut u64, clock: *const u64) -> *mut u64;
        fn create_step(function: *const u64, out: *mut u64) -> *mut u64;
        fn create_site();
        fn skip_site();
        fn fade_site();
        fn movie_site();
        fn volume_site();
        fn set_volume(volume: f32, seconds: f32);
        fn handle_command(handler: *const Handler, command: *const Command, context: *const u8);
        fn LoadLibraryA(name: *const u8) -> *mut c_void;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn CreateWindowExA(
            ex: u32,
            class: *const u8,
            name: *const u8,
            style: u32,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            parent: *mut c_void,
            menu: *mut c_void,
            instance: *mut c_void,
            param: *mut c_void,
        ) -> *mut c_void;
    }

    /// The DLL waits for one.
    fn open_window() {
        const VISIBLE_POPUP: u32 = 0x9000_0000;
        let (class, name, none) = (c"STATIC".as_ptr().cast(), c"game".as_ptr().cast(), null_mut());
        // SAFETY: both names are null-terminated.
        let window = unsafe { CreateWindowExA(0, class, name, VISIBLE_POPUP, 0, 0, 200, 200, none, none, none, none) };
        assert!(!window.is_null(), "no window; is a display available?");
    }

    static GAME_DATA: u64 = 0;
    /// Each text is in the data as the game has it: two bytes for each character.
    static REWARD: [u16; 13] = wide(b"02_GotReward\0");
    static EQUIP: [u16; 9] = wide(b"02_Equip\0");
    static MODAL: [u16; 18] = wide(b"02_Tutorial_Modal\0");
    static TOAST: [u16; 18] = wide(b"02_Tutorial_Toast\0");
    static LIST: [u16; 15] = wide(b"02_Mission_Top\0");
    static MOVIE: [u16; 9] = wide(b"01_Movie\0");
    static DATA_LOG: [u16; 17] = wide(b"02_ArchiveDialog\0");
    static BRIEFING: [u16; 20] = wide(b"01_MovieForBriefing\0");

    const fn wide<const N: usize>(text: &[u8; N]) -> [u16; N] {
        let mut out = [0; N];
        let mut i = 0;
        while i < N {
            out[i] = text[i] as u16;
            i += 1;
        }
        out
    }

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

    #[inline(never)]
    extern "system" fn on_create(_: *const u64, out: *mut u64) -> *mut u64 {
        // SAFETY: only called with the word below.
        unsafe { out.write(77) };
        out
    }

    static mut RAN: i32 = 0;

    #[inline(never)]
    extern "system" fn on_command(number: i32) {
        // SAFETY: there is only one thread that runs commands.
        unsafe { RAN = number };
    }

    extern "system" fn nothing() {}

    /// Handles commands, through a table of functions like the game's.
    #[repr(C)]
    struct Handler(&'static HandlerTable);

    #[repr(C)]
    struct HandlerTable {
        destroy: extern "system" fn(),
        run: unsafe extern "system" fn(*const Handler, *const Command, *const u8),
    }

    static HANDLER: HandlerTable = HandlerTable {
        destroy: nothing,
        run: handle_command,
    };

    #[repr(C)]
    struct Value {
        number: i32,
        unused: i32,
        kind: i32,
    }

    #[repr(C)]
    struct Command {
        table: &'static CommandTable,
        values: [Value; 3],
    }

    #[repr(C)]
    struct CommandTable {
        unused: [extern "system" fn(); 2],
        number: extern "system" fn(&Command) -> i32,
        count: extern "system" fn(&Command) -> i32,
        value: extern "system" fn(&Command, u32) -> *const Value,
    }

    static COMMAND: CommandTable = CommandTable {
        unused: [nothing; 2],
        number: command_number,
        count: command_count,
        value: command_value,
    };

    extern "system" fn command_number(c: &Command) -> i32 {
        c.values[0].number
    }

    extern "system" fn command_count(c: &Command) -> i32 {
        c.values.len() as i32
    }

    extern "system" fn command_value(c: &Command, index: u32) -> *const Value {
        &c.values[index as usize]
    }

    fn run_command(values: [i32; 3]) {
        const INTEGER: i32 = 2;
        let command = Command {
            table: &COMMAND,
            values: values.map(|number| Value {
                number,
                unused: 0,
                kind: INTEGER,
            }),
        };
        let handler = black_box(Handler(&HANDLER));
        // SAFETY: volatile, because the DLL changes the table. Nobody else writes to `RAN`.
        unsafe {
            let run = addr_of!(handler.0.run).read_volatile();
            run(&handler, &command, null());
            assert_eq!(addr_of!(RAN).read_volatile(), values[0], "the command must still run");
        }
    }

    static WINDOW: [u64; 64] = [0; 64];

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

    /// The pointer to the player for movies, which has the main movie at +0xf0.
    static mut MOVIES: u64 = 0;
    static mut MOVIE_PLAYER: [u64; 64] = [0; 64];
    const MAIN_MOVIE: usize = 0xF0 / 8;

    extern "system" fn on_stop(player: *mut u64, which: i32) -> bool {
        assert_eq!(which, 0, "the main movie");
        // SAFETY: only called with the player above.
        unsafe { player.add(MAIN_MOVIE).write_volatile(0) };
        true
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
    fn start_mission(hides: bool) {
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

    fn start_movie() {
        // SAFETY: there is only one thread that touches it.
        unsafe {
            let player = addr_of_mut!(MOVIE_PLAYER).cast::<u64>();
            player.add(MAIN_MOVIE).write_volatile(addr_of!(WINDOW) as u64);
            addr_of_mut!(MOVIES).write_volatile(player as u64);
        }
    }

    fn is_movie_playing() -> bool {
        // SAFETY: as above.
        unsafe { addr_of!(MOVIE_PLAYER).cast::<u64>().add(MAIN_MOVIE).read_volatile() != 0 }
    }

    /// What became of a scene.
    #[derive(Debug, PartialEq, Eq)]
    enum Played {
        /// It was over before anything of it could be seen.
        Never,
        /// It was on the screen for so many frames.
        For(u32),
        ToTheEnd,
    }

    /// Plays a scene while a window is open: for `ready` frames it gets ready, and for 55 it is on the screen. Like the game,
    /// this covers the screen first, and ends a scene that is to be skipped once the screen is black. The player may not skip
    /// one that is `fixed`.
    fn play(number: u64, fixed: bool, ready: u32) -> Played {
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

    /// Runs a window for three frames, and the one in which it closes. If it is `hidden`, it must not open.
    fn show(name: &'static [u16], row: u64, parent: u64, hidden: bool) {
        show_kind(name, row, 0, parent, hidden);
    }

    /// The same for a popup that shows a kind of reward.
    fn show_kind(name: &'static [u16], row: u64, kind: u64, parent: u64, hidden: bool) {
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

    /// Does nothing if the DLL is not to record: with "off" as the argument.
    fn wait_until_ready(mode: &str) {
        let log = || std::fs::read_to_string("ac6-garageskips.log").unwrap_or_default();
        if mode == "off" {
            return sleep(Duration::from_secs(8));
        }
        for _ in 0..300 {
            sleep(Duration::from_millis(100));
            let log = log();
            let recorded = mode == "release" || log.contains("looking for these took");
            if log.contains("--- ready") && recorded {
                return;
            }
        }
        panic!("the DLL did not start");
    }

    pub fn main() {
        let mode = std::env::args().nth(1).expect("record, release, off, none or both");
        black_box((
            create_site as *const (),
            skip_site as *const (),
            fade_site as *const (),
            movie_site as *const (),
            volume_site as *const (),
            addr_of!(EQUIP),
            addr_of!(REWARD),
        ));
        // SAFETY: both names are null-terminated.
        unsafe {
            if mode == "both" {
                assert!(!LoadLibraryA(c"ac6_roguelike.dll".as_ptr().cast()).is_null());
            }
            let library = LoadLibraryA(c"ac6_garageskips.dll".as_ptr().cast());
            assert!(!library.is_null(), "the DLL did not load");
        }
        open_window();
        wait_until_ready(&mode);

        // With "none", every setting is off.
        let hides = mode != "none";
        let window = addr_of!(WINDOW) as u64;
        show(black_box(&REWARD), 0, window, false);
        show(black_box(&MODAL), 2_103_000, window, hides);
        show(black_box(&MODAL), 2_001_100, window, hides);
        show(black_box(&TOAST), 1_500_001, window, hides);
        show(black_box(&LIST), 0, window, false);
        start_movie();
        show(black_box(&BRIEFING), 0, window + 0x10, hides);
        show(black_box(&EQUIP), 0, window, false);
        assert_eq!(is_movie_playing(), !hides, "the movie of a hidden window has to stop");
        start_movie();
        show(black_box(&BRIEFING), 0, window + 0x20, false);
        assert!(is_movie_playing(), "this one is to be seen");
        show(black_box(&EQUIP), 0, window, false);
        show_kind(black_box(&REWARD), 0, 1, window, false);
        show_kind(black_box(&REWARD), 0, 2, window, hides);
        show_kind(black_box(&REWARD), 0, 3, window, hides);
        show_kind(black_box(&REWARD), 0, 4, window, hides);
        show_kind(black_box(&REWARD), 0, 5, window, hides);
        show_kind(black_box(&REWARD), 0, 6, window, false);
        show(black_box(&DATA_LOG), 0, window, hides);
        // Nothing tells which mission it follows, so it could be an ending.
        show(black_box(&MOVIE), 2000, window, false);
        let arrival = if hides { Played::Never } else { Played::ToTheEnd };
        assert_eq!(play(200_010, false, 20), arrival, "the arrival in a mission");
        assert_eq!(play(200_012, true, 20), arrival, "one that the player may not skip");
        start_mission(hides);
        let late = if hides { Played::For(1) } else { Played::ToTheEnd };
        assert_eq!(play(200_011, true, 0), late, "one that is there already");
        for number in [210_001, 10_000_010] {
            assert_eq!(play(number, false, 20), Played::ToTheEnd, "it could be an ending");
        }
        run_command([226, 2_101_030, 0]);
        run_command([1, 91_000_000, 0]);
        let mut out = 0;
        let callable = [CALLABLE.as_ptr() as u64, 41, 7, 8, 9];
        let mut function = [0u64; 8];
        function[7] = callable.as_ptr() as u64;
        // SAFETY: a stored function with the layout of the game's.
        unsafe { assert_eq!(create_step(function.as_ptr(), &mut out), &raw mut out) };
        assert_eq!(out, 77, "the step must be passed on");
        sleep(Duration::from_millis(500));
        println!("host finished: {mode}");
        std::process::exit(0);
    }

    /// The functions of a stored function.
    static CALLABLE: [extern "system" fn(); 4] = [nothing; 4];
}
