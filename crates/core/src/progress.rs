//! Follows which mission the player is in, by the windows that open.

/// What comes after a mission, and before an ending.
const RESULTS: &str = "02_MissionResult";
/// Windows that mean no mission is going on, and none has just ended.
const ELSEWHERE: [&str; 3] = ["01_GarageTerminal", "01_GarageTopMenu", "05_000_Title"];

/// The mission that is going on, or has just ended.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Mission {
    /// It cannot be told, so it could be any.
    #[default]
    Unknown,
    /// None of the story: the garage, training, or the arena.
    None,
    /// With its row in `MissionParam`.
    Story(i32),
}

#[derive(Debug, Default)]
pub struct Progress {
    mission: Mission,
    /// The results of the mission have been shown.
    results: bool,
}

impl Progress {
    /// Has to be called often with the row of the current mission as the game has it, or `None` if it cannot be read.
    pub fn see(&mut self, row: Option<i32>) {
        let mission = match row {
            Some(row @ 2000..9000) => Mission::Story(row),
            // The game may forget the mission before what follows it comes.
            Some(_) => return,
            None => Mission::Unknown,
        };
        if mission != self.mission {
            *self = Self {
                mission,
                results: false,
            };
        }
    }

    /// Has to be called for each window that has opened, after [`Progress::see`].
    pub fn opened(&mut self, name: &str) {
        if ELSEWHERE.contains(&name) {
            *self = Self {
                mission: Mission::None,
                results: false,
            };
        } else if name == RESULTS {
            self.results = true;
        }
    }

    /// The mission of the story that is going on or has just ended, unless an ending may follow it.
    pub fn story(&self) -> Option<i32> {
        match self.mission {
            Mission::Story(row) if !self.may_end() => Some(row),
            _ => None,
        }
    }

    /// Whether an ending may follow: after Shut Down the Closure Satellites, Bring Down the Xylem, and Coral Release,
    /// or if the mission cannot be told.
    pub fn may_end(&self) -> bool {
        matches!(self.mission, Mission::Unknown | Mission::Story(6000..7000))
    }
    /// Whether the scene that is playing could be an ending. Those come after the results.
    pub fn is_at_end(&self) -> bool {
        self.may_end() && (self.results || self.mission == Mission::Unknown)
    }

    /// Whether a mission of the story is going on or has just ended.
    pub fn is_in_story(&self) -> bool {
        matches!(self.mission, Mission::Story(_))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_the_mission_until_the_garage() {
        let mut p = Progress::default();
        assert_eq!((p.story(), p.may_end()), (None, true), "nothing is known yet");
        p.see(Some(9001));
        p.opened("01_GarageTerminal");
        assert_eq!((p.story(), p.may_end()), (None, false), "in the garage");
        p.see(Some(2010));
        p.opened("02_MissionResult");
        for forgotten in [-1, 9001] {
            p.see(Some(forgotten));
            assert_eq!((p.story(), p.may_end()), (Some(2010), false), "{forgotten}");
        }
        for row in [6000, 6010, 6020] {
            p.see(Some(row));
            p.opened("02_MissionResult");
            p.see(Some(-1));
            assert_eq!((p.story(), p.may_end()), (None, true), "{row}");
        }
        p.opened("05_000_Title");
        assert!(!p.may_end());
        p.see(None);
        p.see(Some(-1));
        assert!(p.may_end(), "it could not be read, and may have been any");
    }

    #[test]
    fn an_ending_follows_the_results() {
        let mut p = Progress::default();
        assert!(p.is_at_end(), "nothing is known yet");
        p.see(Some(6020));
        assert!(p.is_in_story() && !p.is_at_end(), "still in the mission");
        p.opened("02_MissionResult");
        for row in [Some(6020), Some(-1), Some(9001)] {
            p.see(row);
            assert!(p.is_at_end(), "{row:?}");
        }
        p.see(Some(6010));
        assert!(!p.is_at_end(), "another mission");
        p.opened("02_MissionResult");
        p.opened("01_GarageTopMenu");
        assert!(!p.is_at_end() && !p.is_in_story());
        p.see(Some(2010));
        p.opened("02_MissionResult");
        assert!(!p.is_at_end(), "no ending follows this one");
    }
}
