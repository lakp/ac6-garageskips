//! Follows which mission the player is in, and how far into it, by the windows that open and close.

/// Windows that show that a map is being loaded.
const LOADING: [&str; 4] = [
    "02_903_NowLoading2",
    "02_904_NowLoading3",
    "02_NowLoading_Sortie",
    "04_NowLoading",
];
/// Windows that mean no mission is going on, and none has just ended.
const ELSEWHERE: [&str; 3] = ["01_GarageTerminal", "01_GarageTopMenu", "05_000_Title"];
/// The mission is over, but what follows still belongs to it.
const RESULTS: &str = "02_MissionResult";
/// What comes within this time after loading, in milliseconds, is there before the player can do anything.
const SOON: u64 = 10_000;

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
    /// How many maps were loaded since the garage or the results of a mission.
    loaded: u32,
    /// The step of the window that is open while loading.
    loading: Option<u64>,
    /// When it closed.
    done: Option<u64>,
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
                ..Self::default()
            };
        } else if name == RESULTS {
            *self = Self {
                mission: self.mission,
                ..Self::default()
            };
        } else if LOADING.contains(&name) {
            self.loaded += 1;
            self.loading = Some(step);
        }
    }

    /// Has to be called for each window that has closed, with the time in milliseconds.
    pub fn closed(&mut self, step: u64, now: u64) {
        if self.loading == Some(step) {
            self.loading = None;
            self.done = Some(now);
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

    /// Whether the first map of a mission is being loaded, or was a moment ago.
    pub fn is_starting(&self, now: u64) -> bool {
        let soon = self.done.is_some_and(|done| now.saturating_sub(done) < SOON);
        self.loaded == 1 && (self.loading.is_some() || soon)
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
        p.opened(RESULTS, 1);
        for forgotten in [-1, 9001] {
            p.see(Some(forgotten));
            assert_eq!((p.story(), p.may_end()), (Some(2010), false), "{forgotten}");
        }
        for row in [6000, 6010, 6020] {
            p.see(Some(row));
            p.opened(RESULTS, 1);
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
    fn starts_only_with_the_first_map() {
        let mut p = Progress::default();
        assert!(!p.is_starting(0));
        p.opened("02_904_NowLoading3", 7);
        assert!(p.is_starting(50), "still loading");
        p.closed(8, 60);
        p.closed(7, 100);
        assert!(p.is_starting(1_100));
        assert!(!p.is_starting(60_000), "in the middle of the mission");
        p.opened("02_904_NowLoading3", 7);
        p.closed(7, 70_000);
        assert!(!p.is_starting(70_100), "the next part of the mission");
        p.opened(RESULTS, 9);
        p.opened("02_NowLoading_Sortie", 7);
        assert!(p.is_starting(80_000), "the next mission");
    }
}
