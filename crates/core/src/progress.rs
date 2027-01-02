//! Follows whether the player is in the story, by the missions and the windows that open.

/// Windows that mean no mission is going on, and none has just ended.
const ELSEWHERE: [&str; 3] = ["01_GarageTerminal", "01_GarageTopMenu", "05_000_Title"];

/// Shut Down the Closure Satellites, Bring Down the Xylem, and Coral Release, which have the endings.
const FINAL: std::ops::Range<i32> = 6000..7000;

#[derive(Debug, Default)]
pub struct Progress {
    /// The row in `MissionParam` of the mission of the story that is going on or has just ended.
    mission: Option<i32>,
}

impl Progress {
    /// Has to be called often with the row of the current mission, or `None` if it cannot be read.
    pub fn see(&mut self, row: Option<i32>) {
        // Any other row tells nothing: the game may forget the mission before what follows it comes.
        if let Some(row @ 2000..9000) = row {
            self.mission = Some(row);
        }
    }

    /// Has to be called for each window that has opened, after [`Progress::see`].
    pub fn opened(&mut self, name: &str) {
        if ELSEWHERE.contains(&name) {
            self.mission = None;
        }
    }

    /// Whether a mission of the story is going on or has just ended. Otherwise it is the garage, training or the arena.
    pub fn in_story(&self) -> bool {
        self.mission.is_some()
    }

    /// Whether that mission has an ending.
    pub fn in_finale(&self) -> bool {
        self.mission.is_some_and(|row| FINAL.contains(&row))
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
                assert_eq!(p.in_finale(), row == 6020, "{row} {forgotten:?}");
            }
            p.opened(elsewhere);
            assert!(!p.in_story() && !p.in_finale(), "{elsewhere}");
            p.see(Some(9408));
            assert!(!p.in_story(), "the arena");
        }
    }
}
