//! Runs the commands of state machines like the game.

use super::nothing;
use std::hint::black_box;
use std::ptr::{addr_of, null};

std::arch::global_asm!(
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
    on_command = sym on_command,
    data = sym GAME_DATA,
);

unsafe extern "system" {
    fn handle_command(handler: *const Handler, command: *const Command, context: *const u8);
}

static GAME_DATA: u64 = 0;
static mut RAN: i32 = 0;

#[inline(never)]
extern "system" fn on_command(number: i32) {
    // SAFETY: there is only one thread that runs commands.
    unsafe { RAN = number };
}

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
pub struct Value {
    number: i32,
    unused: i32,
    kind: i32,
}

#[repr(C)]
pub struct Command {
    table: &'static CommandTable,
    values: [Value; 3],
}

#[repr(C)]
pub struct CommandTable {
    unused: [extern "system" fn(); 2],
    number: extern "system" fn(&Command) -> i32,
    count: extern "system" fn(&Command) -> i32,
    value: extern "system" fn(&Command, u32) -> *const Value,
}

pub static COMMAND: CommandTable = CommandTable {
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

pub fn run_command(values: [i32; 3]) {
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
