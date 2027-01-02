//! What to change in the script of a mission so that it does not wait for a scene that was skipped.

use crate::esd::{Change, Contents};

/// `f321() == 1`: a scene is playing. The game is asked question 321, and the answer is compared to 1.
const PLAYING: [u8; 10] = [0x82, 0x41, 0x01, 0x00, 0x00, 0x84, 0xA6, 0x41, 0x95, 0xA1];
/// Where in that the comparison is, and what makes it "at most". The answer is 0 or 1, so that is always true.
const COMPARISON: u64 = 8;
const AT_MOST: u8 = 0x91;

/// What to change so that the script goes on without a scene. Nothing if it does not wait for one, or is changed already.
pub fn wait_changes(script: &Contents) -> Vec<Change> {
    let waits = script.find(&PLAYING);
    waits
        .filter_map(|wait| script.with_byte(wait + COMPARISON, AT_MOST))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::esd::Machine;
    use crate::memory::fake::{BASE, FakeMemory};

    fn script(m: &FakeMemory) -> Contents {
        let machine = Machine {
            name: "t010320000".into(),
            address: BASE,
            size: m.0.len(),
        };
        Contents::read(m, &machine).unwrap()
    }

    #[test]
    fn goes_on_without_a_scene() {
        // The comparison at the start, in the middle and at the end of a word.
        for place in [0x10, 0x13, 0x17] {
            let mut m = FakeMemory::new(0x40);
            m.put(place, &PLAYING);
            let changes = wait_changes(&script(&m));
            assert_eq!(changes.len(), 1);
            assert!(changes[0].place.is_multiple_of(8), "the game never sees half of it");
            let mut expected = m.0.clone();
            expected[place + 8] = 0x91;
            m.put((changes[0].place - BASE) as usize, &changes[0].to.to_le_bytes());
            assert_eq!(m.0, expected, "nothing else changes");
            assert_eq!(wait_changes(&script(&m)), [], "changed already");
        }
    }

    #[test]
    fn leaves_everything_else() {
        let mut m = FakeMemory::new(0x40);
        // `f321() == 0`
        m.put(0x10, &[0x82, 0x41, 0x01, 0x00, 0x00, 0x84, 0xA6, 0x40, 0x95, 0xA1]);
        assert_eq!(wait_changes(&script(&m)), []);
    }
}
