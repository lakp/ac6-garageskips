//! Follows which mission the player is in, and whether the game is loading, by the windows that open and close.

/// Windows that show that a map is being loaded.
const LOADING: [&str; 4] = [
    "02_903_NowLoading2",
    "02_904_NowLoading3",
    "02_NowLoading_Sortie",
    "04_NowLoading",
];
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
    /// The step of the window that is open while loading.
    loading: Option<u64>,
}

impl Progress {
    /// Has to be called often with the row of the current mission as the game has it, or `None` if it cannot be read.
    pub fn see(&mut self, row: Option<i32>) {
        match row {
            Some(row @ 2000..9000) => self.mission = Mission::Story(row),
            // The game may forget the mission before what follows it comes.
            Some(_) => {}
            None => self.mission = Mission::Unknown,
        }
    }

    /// Has to be called for each window that has opened, with its step, after [`Progress::see`].
    pub fn opened(&mut self, name: &str, step: u64) {
        if ELSEWHERE.contains(&name) {
            *self = Self {
                mission: Mission::None,
                loading: None,
            };
        } else if LOADING.contains(&name) {
            self.loading = Some(step);
        }
    }

    /// Has to be called for each window that has closed.
    pub fn closed(&mut self, step: u64) {
        if self.loading == Some(step) {
            self.loading = None;
        }
    }

    pub fn is_loading(&self) -> bool {
        self.loading.is_some()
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_the_mission_until_the_garage() {
        let mut p = Progress::default();
        assert_eq!((p.story(), p.may_end()), (None, true), "nothing is known yet");
        p.see(Some(9001));
        p.opened("01_GarageTerminal", 1);
        assert_eq!((p.story(), p.may_end()), (None, false), "in the garage");
        p.see(Some(2010));
        p.opened("02_MissionResult", 1);
        for forgotten in [-1, 9001] {
            p.see(Some(forgotten));
            assert_eq!((p.story(), p.may_end()), (Some(2010), false), "{forgotten}");
        }
        for row in [6000, 6010, 6020] {
            p.see(Some(row));
            p.opened("02_MissionResult", 1);
            p.see(Some(-1));
            assert_eq!((p.story(), p.may_end()), (None, true), "{row}");
        }
        p.opened("05_000_Title", 1);
        assert!(!p.may_end());
        p.see(None);
        p.see(Some(-1));
        assert!(p.may_end(), "it could not be read, and may have been any");
    }

    #[test]
    fn knows_when_the_game_is_loading() {
        let mut p = Progress::default();
        assert!(!p.is_loading());
        p.opened("02_904_NowLoading3", 7);
        p.closed(8);
        assert!(p.is_loading(), "another window closed");
        p.opened("01_000_FE", 9);
        assert!(p.is_loading());
        p.closed(7);
        assert!(!p.is_loading());
        p.opened("02_903_NowLoading2", 7);
        p.opened("01_GarageTerminal", 8);
        assert!(!p.is_loading(), "the garage is there");
    }
}
