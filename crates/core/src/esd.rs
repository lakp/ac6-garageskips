//! The state machines ("ESD") that run the garage and the missions: they play voices, open popups and
//! decide what follows when those end. The game keeps them in `EsdRepository`, by name, without
//! the header their files have.

use crate::memory::{Memory, u32_at, u64_at};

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

/// The machine that runs the garage.
pub const GARAGE: &str = "t001000000";

/// The groups of the garage that every voice goes through: messages from people, the computer's voice, and
/// conversations that are overheard.
const VOICES: [u64; 3] = [0x7FFF_FFDE, 0x7FFF_FFD1, 0x7FFF_FFDA];
/// The group of the garage that decides what comes when the player enters it.
const ENTRANCE: u64 = 0x7FFF_FFF8;
/// How many scenes it has, each with voices of its own: for the first visit, for the first one of another
/// playthrough, and for one between these.
const SCENES: usize = 3;
const MAX_GROUPS: u64 = 0x1000;
const GROUP_SIZE: usize = 0x20;
const GROUP_STATES: usize = 0x08;
const GROUP_STATE_COUNT: usize = 0x10;
const MAX_STATES: u64 = 0x40;
const STATE_SIZE: usize = 0x48;
const CONDITIONS: usize = 0x08;
const CONDITION_COUNT: usize = 0x10;
const COMMANDS: usize = 0x18;
const COMMAND_COUNT: usize = 0x20;
const MAX_COMMANDS: u64 = 0x20;
const COMMAND_SIZE: usize = 0x18;
/// In a condition: the state it leads to, its commands, and the conditions inside it.
const CONDITION_SIZE: usize = 0x38;
const TARGET: usize = 0x00;
const RUN: usize = 0x08;
const RUN_COUNT: usize = 0x10;
const INNER: usize = 0x18;
const INNER_COUNT: usize = 0x20;
const MAX_CONDITIONS: u64 = 0x40;
const MAX_DEPTH: u32 = 8;
const MAX_ENTRANCE_STATES: u64 = 0x400;
/// Bank and number of the commands that play a voice line, and that end a group.
const TALK: (i32, i32) = (1, 1);
/// Starts a scene, in a state that has no other command.
const SCENE: (i32, i32) = (1, 63);
const END: (i32, i32) = (7, -1);

/// A pointer in a machine that is to lead elsewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Change {
    pub place: u64,
    pub now: u64,
    pub to: u64,
}

/// What to change so that the garage's groups for voices end right away: their first state leads to their last.
/// Those that are changed already are left out. Fails if any of them is not as expected.
pub fn voice_changes(mem: &impl Memory, machine: &Machine) -> Result<Vec<Change>, String> {
    let range = machine.address..machine.address + machine.size as u64;
    let inside = |address: u64, size: usize| {
        let end = address.checked_add(size as u64);
        (range.contains(&address) && end.is_some_and(|end| end <= range.end))
            .then(|| mem.bytes(address, size))
            .flatten()
    };
    let head = inside(machine.address, HEAD).ok_or("the machine cannot be read")?;
    let groups = u64_at(&head, GROUPS).unwrap_or_default();
    let count = u64_at(&head, GROUP_COUNT)
        .filter(|n| *n <= MAX_GROUPS)
        .unwrap_or_default();
    let groups = inside(groups, count as usize * GROUP_SIZE).ok_or("its groups cannot be read")?;
    let mut changes = Vec::new();
    for voice in VOICES {
        let group = groups
            .chunks(GROUP_SIZE)
            .find(|g| u64_at(g, 0) == Some(voice))
            .ok_or_else(|| format!("there is no group {voice:#x}"))?;
        let change = first_to_last(&inside, group).ok_or_else(|| format!("group {voice:#x} is not as expected"))?;
        changes.extend((change.now != change.to).then_some(change));
    }
    Ok(changes)
}

/// What to change so that the garage has no scenes: whatever leads to one leads to what comes after it. Those that are
/// changed already are left out. Fails if the script is not as expected.
pub fn scene_changes(mem: &impl Memory, machine: &Machine) -> Result<Vec<Change>, String> {
    let range = machine.address..machine.address + machine.size as u64;
    let inside = |address: u64, size: usize| {
        let end = address.checked_add(size as u64);
        (range.contains(&address) && end.is_some_and(|end| end <= range.end))
            .then(|| mem.bytes(address, size))
            .flatten()
    };
    let read = || {
        let head = inside(machine.address, HEAD)?;
        let count = u64_at(&head, GROUP_COUNT).filter(|n| *n <= MAX_GROUPS)?;
        let groups = inside(u64_at(&head, GROUPS)?, count as usize * GROUP_SIZE)?;
        let group = groups.chunks(GROUP_SIZE).find(|g| u64_at(g, 0) == Some(ENTRANCE))?;
        let start = u64_at(group, GROUP_STATES)?;
        let count = u64_at(group, GROUP_STATE_COUNT).filter(|n| (1..=MAX_ENTRANCE_STATES).contains(n))?;
        let states = inside(start, count as usize * STATE_SIZE)?;
        // Every condition of the group, with the state it belongs to, its address, and its data.
        let mut conditions = Vec::new();
        for (i, state) in states.chunks(STATE_SIZE).enumerate() {
            let (list, count) = (u64_at(state, CONDITIONS)?, u64_at(state, CONDITION_COUNT)?);
            collect_conditions(&inside, list, count, MAX_DEPTH, &mut |place, data| {
                conditions.push((i, place, data));
            })?;
        }
        let mut scenes = Vec::new();
        for (i, state) in states.chunks(STATE_SIZE).enumerate() {
            if u64_at(state, COMMAND_COUNT)? != 1 {
                continue;
            }
            let command = inside(u64_at(state, COMMANDS)?, COMMAND_SIZE)?;
            if (u32_at(&command, 0)? as i32, u32_at(&command, 4)? as i32) != SCENE {
                continue;
            }
            let mut own = conditions.iter().filter(|(state, ..)| *state == i);
            let (Some((_, _, next)), None) = (own.next(), own.next()) else {
                return None;
            };
            let next = u64_at(next, TARGET)?;
            let scene = start + (i * STATE_SIZE) as u64;
            let known = next
                .checked_sub(start)
                .is_some_and(|n| n % STATE_SIZE as u64 == 0 && n / (STATE_SIZE as u64) < count);
            (known && next != scene).then_some(())?;
            scenes.push((scene, next));
        }
        (scenes.len() == SCENES).then_some(())?;
        let mut changes = Vec::new();
        for (_, place, data) in &conditions {
            let now = u64_at(data, TARGET)?;
            if let Some((_, next)) = scenes.iter().find(|(scene, _)| *scene == now) {
                place.is_multiple_of(8).then_some(())?;
                changes.push(Change {
                    place: place + TARGET as u64,
                    now,
                    to: *next,
                });
            }
        }
        Some(changes)
    };
    read().ok_or_else(|| format!("group {ENTRANCE:#x} is not as expected"))
}

/// Goes through a list of conditions, and those inside them.
fn collect_conditions(
    inside: &impl Fn(u64, usize) -> Option<Vec<u8>>,
    list: u64,
    count: u64,
    depth: u32,
    found: &mut impl FnMut(u64, Vec<u8>),
) -> Option<()> {
    if count == 0 {
        return Some(());
    }
    (count <= MAX_CONDITIONS && depth > 0).then_some(())?;
    for place in inside(list, count as usize * 8)?.as_chunks::<8>().0 {
        let place = u64::from_le_bytes(*place);
        let condition = inside(place, CONDITION_SIZE)?;
        let (list, count) = (u64_at(&condition, INNER)?, u64_at(&condition, INNER_COUNT)?);
        found(place, condition);
        collect_conditions(inside, list, count, depth - 1, found)?;
    }
    Some(())
}

/// The change that has a group go from its first state to its last, if it is one that plays a voice line.
fn first_to_last(inside: &impl Fn(u64, usize) -> Option<Vec<u8>>, group: &[u8]) -> Option<Change> {
    let start = u64_at(group, GROUP_STATES)?;
    let count = u64_at(group, GROUP_STATE_COUNT).filter(|n| (2..=MAX_STATES).contains(n))?;
    let states = inside(start, count as usize * STATE_SIZE)?;
    let states: Vec<_> = states.chunks(STATE_SIZE).collect();
    let commands = |list: u64, count: u64| -> Option<Vec<(i32, i32)>> {
        if count == 0 {
            return Some(Vec::new());
        }
        let bytes = inside(list, count.min(MAX_COMMANDS) as usize * COMMAND_SIZE)?;
        let command = |c: &[u8]| Some((u32_at(c, 0)? as i32, u32_at(c, 4)? as i32));
        bytes.chunks(COMMAND_SIZE).map(command).collect()
    };
    let entered = |s: &[u8]| commands(u64_at(s, COMMANDS)?, u64_at(s, COMMAND_COUNT)?);
    // The condition of a state that has only one, with nothing inside it.
    let only = |s: &[u8]| -> Option<(u64, Vec<u8>)> {
        (u64_at(s, CONDITION_COUNT)? == 1).then_some(())?;
        let place = u64_at(&inside(u64_at(s, CONDITIONS)?, 8)?, 0)?;
        let condition = inside(place, CONDITION_SIZE)?;
        (u64_at(&condition, INNER_COUNT)? == 0).then_some((place, condition))
    };
    let ends = |s: &[u8]| {
        let (_, condition) = only(s)?;
        let run = commands(u64_at(&condition, RUN)?, u64_at(&condition, RUN_COUNT)?)?;
        (run == [END] && entered(s)?.is_empty()).then_some(())
    };

    let first = states.first().filter(|s| u64_at(s, 0) == Some(0))?;
    let (place, condition) = only(first)?;
    let talks = states.iter().filter(|s| entered(s).is_some_and(|c| c.contains(&TALK)));
    let last: Vec<_> = (0..states.len()).filter(|i| ends(states[*i]).is_some()).collect();
    let [last] = last[..] else { return None };
    let now = u64_at(&condition, TARGET)?;
    let known = now
        .checked_sub(start)
        .is_some_and(|n| n % STATE_SIZE as u64 == 0 && n / (STATE_SIZE as u64) < count);
    let expected = last > 0
        && known
        && talks.count() == 1
        && entered(first)?.is_empty()
        && u64_at(&condition, RUN_COUNT)? == 0
        && place.is_multiple_of(8);
    expected.then_some(Change {
        place: place + TARGET as u64,
        now,
        to: start + (last * STATE_SIZE) as u64,
    })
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

    /// A machine with the three groups for voices, each of a first state, one that talks, and a last one.
    fn garage() -> (FakeMemory, Machine) {
        let mut m = FakeMemory::new(0x2000);
        m.put_ptr(GROUPS, 0x100);
        m.put_i32(GROUP_COUNT, 3);
        for (i, id) in VOICES.into_iter().enumerate() {
            let (group, states) = (0x100 + i * GROUP_SIZE, 0x400 + i * 0x400);
            m.put_i32(group, id as i32);
            m.put_ptr(group + GROUP_STATES, states);
            m.put_i32(group + GROUP_STATE_COUNT, 3);
            for state in 0..3 {
                let at = states + state * STATE_SIZE;
                let (list, condition) = (states + 0x100 + state * 8, states + 0x140 + state * CONDITION_SIZE);
                m.put_i32(at, state as i32);
                m.put_ptr(at + CONDITIONS, list);
                m.put_i32(at + CONDITION_COUNT, 1);
                m.put_ptr(list, condition);
                if state < 2 {
                    m.put_ptr(condition + TARGET, at + STATE_SIZE);
                }
            }
            let (talk, end) = (states + 0x200, states + 0x220);
            m.put_i32(talk, 1);
            m.put_i32(talk + 4, 1);
            m.put_ptr(states + STATE_SIZE + COMMANDS, talk);
            m.put_i32(states + STATE_SIZE + COMMAND_COUNT, 1);
            m.put_i32(end, 7);
            m.put_i32(end + 4, -1);
            m.put_ptr(states + 0x140 + 2 * CONDITION_SIZE + RUN, end);
            m.put_i32(states + 0x140 + 2 * CONDITION_SIZE + RUN_COUNT, 1);
        }
        let machine = Machine {
            name: GARAGE.into(),
            address: BASE,
            size: 0x2000,
        };
        (m, machine)
    }

    #[test]
    fn leads_voices_to_their_end() {
        let (mut m, machine) = garage();
        let changes = voice_changes(&m, &machine).unwrap();
        assert_eq!(changes.len(), 3);
        let first = Change {
            place: BASE + 0x540,
            now: BASE + 0x448,
            to: BASE + 0x490,
        };
        assert_eq!(changes[0], first);
        for c in changes {
            m.put((c.place - BASE) as usize, &c.to.to_le_bytes());
        }
        assert_eq!(voice_changes(&m, &machine), Ok(vec![]), "changed already");
    }

    /// A machine with the group for the entrance. A state leads to each of the three scenes, with a condition inside
    /// another one, and each scene leads to the last state.
    fn entrance() -> (FakeMemory, Machine) {
        let mut m = FakeMemory::new(0x2000);
        m.put_ptr(GROUPS, 0x100);
        m.put_i32(GROUP_COUNT, 1);
        m.put_i32(0x100, ENTRANCE as i32);
        m.put_ptr(0x100 + GROUP_STATES, 0x200);
        m.put_i32(0x100 + GROUP_STATE_COUNT, 7);
        let state = |i: usize| 0x200 + i * STATE_SIZE;
        for i in 0..6 {
            let (at, list, outer, inner) = (state(i), 0x600 + i * 16, 0x800 + i * 0x80, 0x840 + i * 0x80);
            m.put_ptr(at + CONDITIONS, list);
            m.put_i32(at + CONDITION_COUNT, 1);
            m.put_ptr(list, outer);
            if i < 3 {
                m.put_ptr(list + 8, inner);
                m.put_ptr(outer + INNER, list + 8);
                m.put_i32(outer + INNER_COUNT, 1);
                m.put_ptr(inner + TARGET, state(i + 3));
            } else {
                m.put_ptr(outer + TARGET, state(6));
                m.put_ptr(at + COMMANDS, 0x1000 + i * COMMAND_SIZE);
                m.put_i32(at + COMMAND_COUNT, 1);
                m.put_i32(0x1000 + i * COMMAND_SIZE, 1);
                m.put_i32(0x1004 + i * COMMAND_SIZE, 63);
            }
        }
        let machine = Machine {
            name: GARAGE.into(),
            address: BASE,
            size: 0x2000,
        };
        (m, machine)
    }

    #[test]
    fn leads_around_scenes() {
        let (mut m, machine) = entrance();
        let changes = scene_changes(&m, &machine).unwrap();
        assert_eq!(changes.len(), 3);
        let first = Change {
            place: BASE + 0x840,
            now: BASE + 0x200 + 3 * 0x48,
            to: BASE + 0x200 + 6 * 0x48,
        };
        assert_eq!(changes[0], first);
        for c in changes {
            m.put((c.place - BASE) as usize, &c.to.to_le_bytes());
        }
        assert_eq!(scene_changes(&m, &machine), Ok(vec![]), "changed already");
    }

    #[test]
    fn refuses_another_entrance() {
        let refused = |change: &dyn Fn(&mut FakeMemory)| {
            let (mut m, machine) = entrance();
            change(&mut m);
            scene_changes(&m, &machine).is_err()
        };
        assert!(refused(&|m| m.put_i32(0x100, 5)), "the group is missing");
        assert!(refused(&|m| m.put_i32(0x1004 + 3 * COMMAND_SIZE, 64)), "two scenes");
        assert!(
            refused(&|m| m.put(0x800 + 3 * 0x80, &[0xFF; 8])),
            "one leads out of the group"
        );
        assert!(
            refused(&|m| m.put_ptr(0x800 + INNER, 0x600)),
            "conditions inside themselves"
        );
    }

    #[test]
    fn refuses_other_groups() {
        let refused = |change: &dyn Fn(&mut FakeMemory)| {
            let (mut m, machine) = garage();
            change(&mut m);
            voice_changes(&m, &machine).is_err()
        };
        assert!(refused(&|m| m.put_i32(0x100, 5)), "a group is missing");
        assert!(refused(&|m| m.put_i32(0x604, 2)), "nothing talks");
        assert!(refused(&|m| m.put_i32(0x624, 0)), "nothing ends it");
        assert!(
            refused(&|m| m.put_i32(0x540 + INNER_COUNT, 1)),
            "the first condition has others inside"
        );
        assert!(refused(&|m| m.put(0x540, &[0xFF; 8])), "it leads out of the group");
        assert!(refused(&|m| m.put_i32(GROUP_COUNT, 0x7FFF)), "too many groups");
    }
}
