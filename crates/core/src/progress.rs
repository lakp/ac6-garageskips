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

/// What can tell a part of the story.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Film {
    /// In real time.
    Scene,
    Movie,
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

    /// The mission of the story that is going on or has just ended.
    pub fn story(&self) -> Option<i32> {
        match self.mission {
            Mission::Story(row) => Some(row),
            _ => None,
        }
    }

    /// Whether what plays now could be an ending, which must never be skipped. Endings come after the results of Shut Down
    /// the Closure Satellites, Bring Down the Xylem, and Coral Release. If the mission cannot be told, anything could be one.
    pub fn could_be_ending(&self, film: Film) -> bool {
        match self.mission {
            Mission::Unknown => true,
            // Scenes play throughout these missions, but no movie is known from them that is not an ending.
            Mission::Story(6000..7000) => self.results || film == Film::Movie,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether a scene and a movie could be endings.
    fn endings(p: &Progress) -> (bool, bool) {
        (p.could_be_ending(Film::Scene), p.could_be_ending(Film::Movie))
    }

    #[test]
    fn remembers_the_mission_until_the_garage() {
        let mut p = Progress::default();
        assert_eq!((p.story(), endings(&p)), (None, (true, true)), "nothing is known yet");
        p.see(Some(9001));
        p.opened("01_GarageTerminal");
        assert_eq!((p.story(), endings(&p)), (None, (false, false)), "in the garage");
        p.see(Some(2010));
        p.opened("02_MissionResult");
        for forgotten in [-1, 9001] {
            p.see(Some(forgotten));
            assert_eq!((p.story(), endings(&p)), (Some(2010), (false, false)), "{forgotten}");
        }
        p.opened("05_000_Title");
        assert_eq!((p.story(), endings(&p)), (None, (false, false)));
        p.see(None);
        p.see(Some(-1));
        assert_eq!(endings(&p), (true, true), "it could not be read, and may have been any");
    }

    #[test]
    fn an_ending_follows_the_results() {
        let mut p = Progress::default();
        for row in [6000, 6010, 6020] {
            p.see(Some(row));
            assert_eq!(
                (p.story(), endings(&p)),
                (Some(row), (false, true)),
                "still in the mission"
            );
            p.opened("02_MissionResult");
            for seen in [Some(row), Some(-1), Some(9001)] {
                p.see(seen);
                assert_eq!(endings(&p), (true, true), "{row} {seen:?}");
            }
        }
        p.opened("01_GarageTopMenu");
        assert_eq!((p.story(), endings(&p)), (None, (false, false)));
    }
}
