//! What to change in the garage's script so that it plays no voices and no scenes, and does not wait for nothing.

use crate::esd::{Change, Command, Condition, Contents, State};

/// The groups that every voice goes through: messages from people, the computer's voice, and conversations that are
/// overheard.
const VOICES: [u64; 3] = [0x7FFF_FFDE, 0x7FFF_FFD1, 0x7FFF_FFDA];
/// The group that decides what comes when the player enters the garage.
const ENTRANCE: u64 = 0x7FFF_FFF8;
/// How many scenes it has, each with voices of its own: for the first visit, for the first one of another
/// playthrough, and for one between these.
const SCENES: usize = 3;

/// The group that only waits for two seconds. It runs before each message.
const PAUSE: u64 = 0x7FFF_FFF0;

/// `f103() >= 2`: the state is at least two seconds old.
const TWO_SECONDS: [u8; 10] = [0x82, 0x67, 0x00, 0x00, 0x00, 0x84, 0xA6, 0x42, 0x94, 0xA1];
/// Where in that the seconds are, and what makes them 0.
const SECONDS: usize = 7;
const ZERO: u8 = 0x40;

/// Plays a voice line.
const TALK: Command = (1, 1);
/// Starts a scene, in a state that has no other command.
const SCENE: Command = (1, 63);
/// Ends a group.
const END: Command = (7, -1);

/// What to change so that the groups for voices end right away: their first state leads to their last. Those that are
/// changed already are left out. Fails if any of them is not as expected.
pub fn voice_changes(script: &Contents) -> Result<Vec<Change>, String> {
    let change = |group| -> Result<_, String> {
        let states = script.group(group);
        let found = states.as_deref().and_then(first_and_last);
        let (first, last) = found.ok_or_else(|| unexpected(group))?;
        Ok(first.lead_to(last.address))
    };
    let changes: Result<Vec<_>, _> = VOICES.into_iter().map(change).collect();
    Ok(changes?.into_iter().flatten().collect())
}

/// The condition that leads out of a group's first state, and the last state, if the group plays a voice line.
fn first_and_last(states: &[State]) -> Option<(&Condition, &State)> {
    let first = states.first().filter(|s| s.id == 0 && s.commands.is_empty())?;
    let condition = first.only_condition().filter(|c| c.commands.is_empty())?;
    let ends = |s: &&State| s.commands.is_empty() && s.only_condition().is_some_and(|c| c.commands == [END]);
    let last = only(states.iter().filter(ends))?;
    only(states.iter().filter(|s| s.commands.contains(&TALK)))?;
    (last != first && is_state(states, condition.target)).then_some((condition, last))
}

/// What to change so that there are no scenes: whatever leads to one leads to what comes after it. Those that are
/// changed already are left out. Fails if the script is not as expected.
pub fn scene_changes(script: &Contents) -> Result<Vec<Change>, String> {
    let states = script.group(ENTRANCE).ok_or_else(|| unexpected(ENTRANCE))?;
    // Each scene, and the state that comes after it.
    let scenes = states.iter().filter(|s| s.commands == [SCENE]).map(|scene| {
        let next = scene.only_condition()?.target;
        (is_state(&states, next) && next != scene.address).then_some((scene.address, next))
    });
    let scenes: Option<Vec<_>> = scenes.collect();
    let scenes = scenes
        .filter(|s| s.len() == SCENES)
        .ok_or_else(|| unexpected(ENTRANCE))?;
    let conditions = states.iter().flat_map(|s| &s.conditions).flat_map(Condition::all);
    let changes = conditions.filter_map(|condition| {
        let (_, next) = scenes.iter().find(|(scene, _)| *scene == condition.target)?;
        condition.lead_to(*next)
    });
    Ok(changes.collect())
}

/// What to change so that there is no pause before messages. Nothing if it is changed already. Fails if the script is not
/// as expected.
pub fn pause_changes(script: &Contents) -> Result<Vec<Change>, String> {
    let change = pause_change(script).ok_or_else(|| unexpected(PAUSE))?;
    Ok(change.into_iter().collect())
}

/// `Some(None)` if it is changed already.
fn pause_change(script: &Contents) -> Option<Option<Change>> {
    let mut changed = TWO_SECONDS;
    changed[SECONDS] = ZERO;
    let states = script.group(PAUSE)?;
    let test = &states.first()?.only_condition()?.test;
    if test.code == changed {
        return Some(None);
    }
    let change = || script.with_byte(test.address + SECONDS as u64, ZERO);
    (test.code == TWO_SECONDS).then(change)?.map(Some)
}

fn unexpected(group: u64) -> String {
    format!("group {group:#x} is not as expected")
}

fn is_state(states: &[State], address: u64) -> bool {
    states.iter().any(|s| s.address == address)
}

fn only<T>(mut all: impl Iterator<Item = T>) -> Option<T> {
    all.next().filter(|_| all.next().is_none())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::esd::Machine;
    use crate::memory::fake::{BASE, FakeMemory};

    // Where a machine, a group, a state, and a condition have their lists, and the lengths of these.
    const GROUPS: usize = 0x18;
    const GROUP_COUNT: usize = 0x20;
    const GROUP_SIZE: usize = 0x20;
    const GROUP_STATES: usize = 0x08;
    const GROUP_STATE_COUNT: usize = 0x10;
    const STATE_SIZE: usize = 0x48;
    const CONDITIONS: usize = 0x08;
    const CONDITION_COUNT: usize = 0x10;
    const COMMANDS: usize = 0x18;
    const COMMAND_COUNT: usize = 0x20;
    const COMMAND_SIZE: usize = 0x18;
    const CONDITION_SIZE: usize = 0x38;
    const TARGET: usize = 0x00;
    const RUN: usize = 0x08;
    const RUN_COUNT: usize = 0x10;
    const INNER: usize = 0x18;
    const INNER_COUNT: usize = 0x20;

    fn contents(m: &FakeMemory) -> Contents {
        let machine = Machine {
            name: "t001000000".into(),
            address: BASE,
            size: m.0.len(),
        };
        Contents::read(m, &machine).unwrap()
    }

    /// A machine with the three groups for voices, each of a first state, one that talks, and a last one.
    fn garage() -> FakeMemory {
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
        m
    }

    #[test]
    fn leads_voices_to_their_end() {
        let mut m = garage();
        let changes = voice_changes(&contents(&m)).unwrap();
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
        assert_eq!(voice_changes(&contents(&m)), Ok(vec![]), "changed already");
    }

    /// A machine with the group for the entrance. A state leads to each of the three scenes, with a condition inside
    /// another one, and each scene leads to the last state.
    fn entrance() -> FakeMemory {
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
        m
    }

    #[test]
    fn leads_around_scenes() {
        let mut m = entrance();
        let changes = scene_changes(&contents(&m)).unwrap();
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
        assert_eq!(scene_changes(&contents(&m)), Ok(vec![]), "changed already");
    }

    #[test]
    fn refuses_another_entrance() {
        let refused = |change: &dyn Fn(&mut FakeMemory)| {
            let mut m = entrance();
            change(&mut m);
            scene_changes(&contents(&m)).is_err()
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

    /// Not at the start of a word, as in the game.
    const TEST: usize = 0x292;

    /// A machine with the group for the pause.
    fn pause() -> FakeMemory {
        let mut m = FakeMemory::new(0x400);
        m.put_ptr(GROUPS, 0x100);
        m.put_i32(GROUP_COUNT, 1);
        m.put_i32(0x100, PAUSE as i32);
        m.put_ptr(0x100 + GROUP_STATES, 0x200);
        m.put_i32(0x100 + GROUP_STATE_COUNT, 1);
        m.put_ptr(0x200 + CONDITIONS, 0x248);
        m.put_i32(0x200 + CONDITION_COUNT, 1);
        m.put_ptr(0x248, 0x250);
        m.put_ptr(0x250 + 0x28, TEST);
        m.put_i32(0x250 + 0x30, TWO_SECONDS.len() as i32);
        m.put(TEST, &TWO_SECONDS);
        m
    }

    #[test]
    fn goes_on_without_a_pause() {
        let mut m = pause();
        let changes = pause_changes(&contents(&m)).unwrap();
        assert_eq!(changes.len(), 1);
        let mut expected = m.0.clone();
        expected[TEST + 7] = 0x40;
        m.put((changes[0].place - BASE) as usize, &changes[0].to.to_le_bytes());
        assert_eq!(m.0, expected, "nothing else changes");
        assert_eq!(pause_changes(&contents(&m)), Ok(vec![]), "changed already");
    }

    #[test]
    fn refuses_another_pause() {
        let refused = |change: &dyn Fn(&mut FakeMemory)| {
            let mut m = pause();
            change(&mut m);
            pause_changes(&contents(&m)).is_err()
        };
        assert!(refused(&|m| m.put_i32(0x100, 5)), "the group is missing");
        assert!(refused(&|m| m.put(TEST + SECONDS, &[0x43])), "three seconds");
    }

    #[test]
    fn refuses_other_groups() {
        let refused = |change: &dyn Fn(&mut FakeMemory)| {
            let mut m = garage();
            change(&mut m);
            voice_changes(&contents(&m)).is_err()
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
