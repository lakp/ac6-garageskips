//! What to change in the script of a mission so that it does not wait for a scene that was skipped.

use crate::esd::{Change, Condition, Contents};

/// Scripts of missions have names that start with this.
const MISSION: &str = "t01";

/// `f321() == 1`: a scene is playing. The game is asked question 321, and the answer is compared to 1.
const PLAYING: [u8; 10] = formula(0x41, EQUAL);
const EQUAL: u8 = 0x95;
const AT_MOST: u8 = 0x91;

const fn formula(number: u8, comparison: u8) -> [u8; 10] {
    const END: u8 = 0xA1;
    [0x82, 0x41, 0x01, 0x00, 0x00, 0x84, 0xA6, number, comparison, END]
}

/// The last eight bytes of a formula.
fn end(formula: [u8; 10]) -> u64 {
    let [_, _, end @ ..] = formula;
    u64::from_le_bytes(end)
}

pub fn is_mission(name: &str) -> bool {
    name.starts_with(MISSION)
}

/// What to change so that the script goes on without a scene: the answer is 0 or 1, so it is always at most 1. Nothing if
/// the script does not wait for one, or is changed already. Fails if the script makes no sense.
pub fn wait_changes(script: &Contents) -> Result<Vec<Change>, String> {
    let states = script.all_states().ok_or("it is not as expected")?;
    let conditions = states.iter().flat_map(|s| &s.conditions).flat_map(Condition::all);
    let mut changes: Vec<_> = conditions
        .filter(|c| c.formula.1 == PLAYING)
        .map(|c| Change {
            place: c.formula.0 + 2,
            now: end(PLAYING),
            to: end(formula(0x41, AT_MOST)),
        })
        .collect();
    // Conditions can share a formula.
    changes.sort_by_key(|c| c.place);
    changes.dedup();
    Ok(changes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::esd::Machine;
    use crate::memory::fake::{BASE, FakeMemory};

    /// A group of one state, whose condition has another inside it. Both have a formula.
    fn script(outer: &[u8], inner: &[u8]) -> Contents {
        let mut m = FakeMemory::new(0x400);
        // Each list, and how many it has.
        for (at, target) in [(0x18, 0x40), (0x48, 0x80), (0x88, 0x100), (0x158, 0x108)] {
            m.put_ptr(at, target);
            m.put_i32(at + 8, 1);
        }
        for (list, condition, formula, bytes) in [(0x100, 0x140, 0x203, outer), (0x108, 0x180, 0x243, inner)] {
            m.put_ptr(list, condition);
            m.put_ptr(condition + 0x28, formula);
            m.put_i32(condition + 0x30, bytes.len() as i32);
            m.put(formula, bytes);
        }
        let machine = Machine {
            name: "t010320000".into(),
            address: BASE,
            size: 0x400,
        };
        Contents::read(&m, &machine).unwrap()
    }

    const ALWAYS: [u8; 2] = [0x41, 0xA1];

    #[test]
    fn goes_on_without_a_scene() {
        for (outer, inner, place) in [(&PLAYING[..], &ALWAYS[..], 0x203), (&ALWAYS, &PLAYING, 0x243)] {
            let changes = wait_changes(&script(outer, inner)).unwrap();
            assert_eq!(changes.len(), 1);
            assert_eq!(changes[0].place, BASE + place + 2);
            assert_eq!(changes[0].now.to_le_bytes(), [1, 0, 0, 0x84, 0xA6, 0x41, 0x95, 0xA1]);
            assert_eq!(changes[0].to.to_le_bytes(), [1, 0, 0, 0x84, 0xA6, 0x41, 0x91, 0xA1]);
        }
    }

    #[test]
    fn leaves_everything_else() {
        let changed = formula(0x41, AT_MOST);
        let over = formula(0x40, EQUAL);
        assert_eq!(wait_changes(&script(&changed, &over)), Ok(Vec::new()));
    }

    #[test]
    fn knows_scripts_of_missions() {
        assert!(is_mission("t010320000"));
        assert!(!is_mission("t001000000") && !is_mission("t000000560"));
    }
}
