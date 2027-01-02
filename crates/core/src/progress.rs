//! Follows whether the player is in the story, by the missions and the windows that open.

/// Windows that mean no mission is going on, and none has just ended.
const ELSEWHERE: [&str; 3] = ["01_GarageTerminal", "01_GarageTopMenu", "05_000_Title"];

#[derive(Debug, Default)]
pub struct Progress {
    in_story: bool,
}

impl Progress {
    /// Has to be called often with the row of the current mission in `MissionParam`, or `None` if it cannot be read.
    pub fn see(&mut self, row: Option<i32>) {
        // Any other row tells nothing: the game may forget the mission before what follows it comes.
        if matches!(row, Some(2000..9000)) {
            self.in_story = true;
        }
    }

    /// Has to be called for each window that has opened, after [`Progress::see`].
    pub fn opened(&mut self, name: &str) {
        if ELSEWHERE.contains(&name) {
            self.in_story = false;
        }
    }

    /// Whether a mission of the story is going on or has just ended. Otherwise it is the garage, training or the arena.
    pub fn in_story(&self) -> bool {
        self.in_story
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_the_mission_until_the_garage() {
        let mut p = Progress::default();
        assert!(!p.in_story(), "nothing is known yet");
        for (row, elsewhere) in [(2010, "01_GarageTerminal"), (6020, "05_000_Title")] {
            p.see(Some(row));
            p.opened("02_MissionResult");
            for forgotten in [Some(-1), Some(9001), None] {
                p.see(forgotten);
                assert!(p.in_story(), "{row} {forgotten:?}");
            }
            p.opened(elsewhere);
            assert!(!p.in_story(), "{elsewhere}");
            p.see(Some(9408));
            assert!(!p.in_story(), "the arena");
        }
    }
}
