//! The state machines ("ESD") that run the garage and the missions: they play voices, open popups and
//! decide what follows when those end. The game keeps them in `EsdRepository`, by name, without
//! the header their files have.

use crate::memory::{Memory, u32_at, u64_at};
use memchr::memmem;

const BUCKET_COUNT: u64 = 0x94;
const BUCKETS: u64 = 0x98;
const MAX_BUCKETS: i32 = 0x1000;
const MAX_CHAIN: usize = 0x100;

const NODE_NAME: u64 = 0x18;
const NODE_NAME_LENGTH: u64 = 0x28;
const NODE_NEXT: u64 = 0x50;
const NODE_HOLDER: u64 = 0x78;
const HOLDER_MACHINE: u64 = 0x08;
/// Shorter names are stored differently, and none of the game's are.
const NAME_LENGTHS: std::ops::RangeInclusive<u64> = 8..=64;

const HEAD: usize = 0x38;
const GROUPS: usize = 0x18;
const GROUP_COUNT: usize = 0x20;
/// The machine's own name comes last.
const LAST: usize = 0x28;
const LAST_LENGTH: usize = 0x30;
const MAX_SIZE: u64 = 0x40_0000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Machine {
    /// `t` and nine digits. For a mission, `t01` and then the digits of its map, `m01_XX_YY_ZZ`.
    pub name: String,
    pub address: u64,
    /// Pointers in here are absolute addresses.
    pub size: usize,
}

/// Every state machine that is loaded.
pub fn machines(mem: &impl Memory, repository: u64) -> Vec<Machine> {
    let mut out = Vec::new();
    let count = mem
        .i32(repository + BUCKET_COUNT)
        .filter(|n| (1..=MAX_BUCKETS).contains(n));
    let (Some(count), Some(buckets)) = (count, mem.ptr(repository + BUCKETS)) else {
        return out;
    };
    for bucket in 0..count as u64 {
        let mut next = mem.ptr(buckets + 8 * bucket);
        for _ in 0..MAX_CHAIN {
            let Some(node) = next else { break };
            out.extend(machine(mem, node));
            next = mem.ptr(node + NODE_NEXT);
        }
    }
    out
}

fn machine(mem: &impl Memory, node: u64) -> Option<Machine> {
    let length = mem.u64(node + NODE_NAME_LENGTH).filter(|n| NAME_LENGTHS.contains(n))?;
    let name = mem.bytes(mem.ptr(node + NODE_NAME)?, 2 * length as usize)?;
    let name: Vec<_> = name.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
    let address = mem.ptr(mem.ptr(node + NODE_HOLDER)? + HOLDER_MACHINE)?;
    let head = mem.bytes(address, HEAD)?;
    let end = u64_at(&head, LAST)?.checked_add(u64_at(&head, LAST_LENGTH)?.checked_mul(2)?)?;
    let size = end.checked_sub(address)?;
    let plausible = u32_at(&head, 0)? == 1
        && u64_at(&head, GROUP_COUNT)? > 0
        && (address..end).contains(&u64_at(&head, GROUPS)?)
        && size <= MAX_SIZE;
    plausible.then(|| Machine {
        name: String::from_utf16_lossy(&name),
        address,
        size: size as usize,
    })
}

const MAX_GROUPS: u64 = 0x1000;
const GROUP_SIZE: usize = 0x20;
const STATES: usize = 0x08;
const STATE_COUNT: usize = 0x10;
const MAX_STATES: u64 = 0x400;

const STATE_SIZE: usize = 0x48;
const CONDITIONS: usize = 0x08;
const CONDITION_COUNT: usize = 0x10;
const MAX_CONDITIONS: u64 = 0x40;
const ENTERED: usize = 0x18;
const ENTERED_COUNT: usize = 0x20;

const CONDITION_SIZE: usize = 0x38;
const TARGET: usize = 0x00;
const RUN: usize = 0x08;
const RUN_COUNT: usize = 0x10;
const INNER: usize = 0x18;
const INNER_COUNT: usize = 0x20;
const TEST: usize = 0x28;
const TEST_LENGTH: usize = 0x30;
const MAX_TEST: u64 = 0x1000;
const MAX_DEPTH: u32 = 8;

const COMMAND_SIZE: usize = 0x18;
const MAX_COMMANDS: u64 = 0x100;

/// A command, by its bank and number.
pub type Command = (i32, i32);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub address: u64,
    pub id: u64,
    pub conditions: Vec<Condition>,
    /// What runs when the state begins.
    pub commands: Vec<Command>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Condition {
    pub address: u64,
    /// The address of the state it leads to, or 0.
    pub target: u64,
    /// What runs once it is met.
    pub commands: Vec<Command>,
    /// Checked once this one is met.
    pub inner: Vec<Condition>,
    pub test: Test,
}

/// What has to be true for a condition to be met, in the scripts' own code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Test {
    pub address: u64,
    pub code: Vec<u8>,
}

/// Eight bytes of a machine that are to change, such as a pointer that is to lead elsewhere. Their address is a
/// multiple of 8, so they change in one go, and the game never sees half of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Change {
    pub place: u64,
    pub now: u64,
    pub to: u64,
}

impl State {
    /// Its condition, if it has only one, with nothing inside it.
    pub fn only_condition(&self) -> Option<&Condition> {
        match &self.conditions[..] {
            [one] if one.inner.is_empty() => Some(one),
            _ => None,
        }
    }
}

impl Condition {
    /// This one and those inside it.
    pub fn all(&self) -> Vec<&Condition> {
        let inner = self.inner.iter().flat_map(Condition::all);
        std::iter::once(self).chain(inner).collect()
    }

    /// What to change so that it leads to this state, or `None` if it does already.
    pub fn lead_to(&self, state: u64) -> Option<Change> {
        (self.target != state).then_some(Change {
            place: self.address + TARGET as u64,
            now: self.target,
            to: state,
        })
    }
}

/// The contents of a machine, copied from the game.
pub struct Contents {
    address: u64,
    bytes: Vec<u8>,
}

impl Contents {
    pub fn read(mem: &impl Memory, machine: &Machine) -> Option<Self> {
        Some(Self {
            address: machine.address,
            bytes: mem.bytes(machine.address, machine.size)?,
        })
    }

    /// The addresses of these bytes, wherever they are.
    pub fn find(&self, bytes: &[u8]) -> impl Iterator<Item = u64> {
        memmem::find_iter(&self.bytes, bytes).map(|at| self.address + at as u64)
    }

    /// The change that puts `byte` at this address, and leaves what is around it.
    pub fn with_byte(&self, address: u64, byte: u8) -> Option<Change> {
        let place = address & !7;
        let now = u64_at(self.at(place, 8)?, 0)?;
        let mut to = now.to_le_bytes();
        to[(address - place) as usize] = byte;
        Some(Change {
            place,
            now,
            to: u64::from_le_bytes(to),
        })
    }

    /// The states of a group, or `None` if there is no such group or any part of it makes no sense.
    pub fn group(&self, id: u64) -> Option<Vec<State>> {
        let head = self.at(self.address, HEAD)?;
        let groups = self.list(head, GROUPS, GROUP_COUNT, GROUP_SIZE, MAX_GROUPS)?;
        let (_, group) = groups.into_iter().find(|(_, g)| u64_at(g, 0) == Some(id))?;
        let states = self.list(group, STATES, STATE_COUNT, STATE_SIZE, MAX_STATES)?;
        let state = |(address, data)| {
            Some(State {
                address,
                id: u64_at(data, 0)?,
                conditions: self.conditions(data, CONDITIONS, CONDITION_COUNT, MAX_DEPTH)?,
                commands: self.commands(data, ENTERED, ENTERED_COUNT)?,
            })
        };
        states.into_iter().map(state).collect()
    }

    fn conditions(&self, owner: &[u8], list: usize, count: usize, depth: u32) -> Option<Vec<Condition>> {
        let pointers = self.list(owner, list, count, 8, MAX_CONDITIONS)?;
        if !pointers.is_empty() && depth == 0 {
            return None;
        }
        let condition = |(_, pointer)| {
            // For [`Change`].
            let address = u64_at(pointer, 0).filter(|a| a.is_multiple_of(8))?;
            let data = self.at(address, CONDITION_SIZE)?;
            Some(Condition {
                address,
                target: u64_at(data, TARGET)?,
                commands: self.commands(data, RUN, RUN_COUNT)?,
                inner: self.conditions(data, INNER, INNER_COUNT, depth - 1)?,
                test: self.test(data)?,
            })
        };
        pointers.into_iter().map(condition).collect()
    }

    fn test(&self, condition: &[u8]) -> Option<Test> {
        let (address, length) = (u64_at(condition, TEST)?, u64_at(condition, TEST_LENGTH)?);
        // The address of an empty one means nothing.
        let code = match length {
            0 => &[],
            1..=MAX_TEST => self.at(address, length as usize)?,
            _ => return None,
        };
        Some(Test {
            address,
            code: code.to_vec(),
        })
    }

    fn commands(&self, owner: &[u8], list: usize, count: usize) -> Option<Vec<Command>> {
        let commands = self.list(owner, list, count, COMMAND_SIZE, MAX_COMMANDS)?;
        let command = |(_, c)| Some((u32_at(c, 0)? as i32, u32_at(c, 4)? as i32));
        commands.into_iter().map(command).collect()
    }

    /// The elements of a list, each with its address. `owner` has the list's address at `list`, and its length at
    /// `count`. The address of an empty one means nothing.
    fn list(&self, owner: &[u8], list: usize, count: usize, size: usize, most: u64) -> Option<Vec<(u64, &[u8])>> {
        let (start, count) = (u64_at(owner, list)?, u64_at(owner, count)?);
        if count == 0 {
            return Some(Vec::new());
        }
        if count > most {
            return None;
        }
        let elements = self.at(start, count as usize * size)?.chunks(size);
        Some((start..).step_by(size).zip(elements).collect())
    }

    fn at(&self, address: u64, size: usize) -> Option<&[u8]> {
        let start = usize::try_from(address.checked_sub(self.address)?).ok()?;
        self.bytes.get(start..start.checked_add(size)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::fake::{BASE, FakeMemory};

    fn repository() -> FakeMemory {
        let mut m = FakeMemory::new(0x1000);
        m.put_i32(BUCKET_COUNT as usize, 2);
        m.put_ptr(BUCKETS as usize, 0x100);
        m.put_ptr(0x108, 0x200); // the first bucket is empty
        for (node, name, machine) in [(0x200, "t010260000", 0x600), (0x300, "t000000201", 0x700)] {
            let utf16: Vec<_> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
            m.put(node + 0x80, &utf16);
            m.put_ptr(node + NODE_NAME as usize, node + 0x80);
            m.put_i32(node + NODE_NAME_LENGTH as usize, 10);
            m.put_ptr(node + NODE_HOLDER as usize, node + 0xC0);
            m.put_ptr(node + 0xC0 + HOLDER_MACHINE as usize, machine);
            m.put_i32(machine, 1);
            m.put_ptr(machine + GROUPS, machine + 0x48);
            m.put_i32(machine + GROUP_COUNT, 3);
            m.put_ptr(machine + LAST, machine + 0x80);
            m.put_i32(machine + LAST_LENGTH, 11);
        }
        m.put_ptr(0x200 + NODE_NEXT as usize, 0x300);
        m
    }

    #[test]
    fn lists_machines_by_name() {
        let found = machines(&repository(), BASE);
        let names: Vec<_> = found.iter().map(|m| (&m.name[..], m.address - BASE, m.size)).collect();
        assert_eq!(names, [("t010260000", 0x600, 0x96), ("t000000201", 0x700, 0x96)]);
    }

    #[test]
    fn skips_machines_that_make_no_sense() {
        let mut m = repository();
        m.put_i32(0x600, 7);
        m.put(0x700 + LAST, &0u64.to_le_bytes());
        assert!(machines(&m, BASE).is_empty());
        assert!(machines(&FakeMemory::new(0x1000), BASE).is_empty());
    }

    #[test]
    fn a_loop_in_the_table_ends() {
        let mut m = repository();
        m.put_ptr(0x300 + NODE_NEXT as usize, 0x200);
        assert_eq!(machines(&m, BASE).len(), MAX_CHAIN);
    }
}
