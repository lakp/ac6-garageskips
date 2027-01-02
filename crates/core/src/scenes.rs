//! Decides which real-time scenes are to be skipped. A scene's number is that of its file: `s10_00_0020` is 10000020.

use crate::skips::{has_ending, is_story};

/// Why a scene is to be skipped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Leaving the garage.
    Launch,
    /// The AC arrives for a sortie.
    Arrival,
    /// Another one that belongs to no mission in particular.
    Shared,
    /// The story scene that a mission starts with.
    Opening,
}

/// Windows that show that a map is being loaded.
const LOADING: [&str; 4] = [
    "02_903_NowLoading2",
    "02_904_NowLoading3",
    "02_NowLoading_Sortie",
    "04_NowLoading",
];
/// After one of these, the next map is that of another mission, or of the garage.
const BETWEEN: [&str; 3] = ["01_GarageTerminal", "02_MissionResult", "05_000_Title"];
/// A scene that starts within this time after loading, in milliseconds, is there before the player can do anything.
const SOON: u64 = 10_000;

/// What is known about the time since the mission started.
#[derive(Debug, Default)]
pub struct Scenes {
    /// How many maps were loaded since the garage or the results of a mission.
    loaded: u32,
    /// The step of the window that is open while loading.
    loading: Option<u64>,
    /// When it closed.
    done: Option<u64>,
}

impl Scenes {
    /// Has to be called for each window that has opened, with its step.
    pub fn opened(&mut self, name: &str, step: u64) {
        if BETWEEN.contains(&name) {
            *self = Self::default();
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

    /// What a scene that has just started is, if it is one to skip. `mission` is the row of the current mission.
    pub fn kind(&self, number: i32, mission: Option<i32>, now: u64) -> Option<Kind> {
        match number / 10_000 {
            10 => Some(Kind::Launch),
            20 => Some(Kind::Arrival),
            // Not all of these are known, so none is skipped where an ending could be among them.
            21..=25 => (!mission.is_some_and(has_ending)).then_some(Kind::Shared),
            100.. => {
                let soon = self.loading.is_some() || self.done.is_some_and(|done| now.saturating_sub(done) < SOON);
                let opening = self.loaded == 1 && soon && mission.is_some_and(|m| is_story(m) && !has_ending(m));
                opening.then_some(Kind::Opening)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_scenes_that_missions_share() {
        let scenes = Scenes::default();
        for (number, kind) in [
            (100_000, Some(Kind::Launch)),
            (200_011, Some(Kind::Arrival)),
            (210_001, Some(Kind::Shared)),
            (250_020, Some(Kind::Shared)),
            (500_000, None),
            (0, None),
            (-1, None),
            (10_000_010, None),
        ] {
            assert_eq!(scenes.kind(number, Some(2010), 0), kind, "{number}");
        }
        assert_eq!(scenes.kind(210_001, Some(6010), 0), None, "before an ending");
        assert_eq!(scenes.kind(200_011, Some(6010), 0), Some(Kind::Arrival));
    }

    #[test]
    fn skips_only_the_first_story_scene() {
        const SCENE: i32 = 10_000_010;
        let mut scenes = Scenes::default();
        scenes.opened("02_904_NowLoading3", 7);
        assert_eq!(scenes.kind(SCENE, Some(2010), 50), Some(Kind::Opening), "still loading");
        scenes.closed(8, 60);
        scenes.closed(7, 100);
        assert_eq!(scenes.kind(SCENE, Some(2010), 1_100), Some(Kind::Opening));
        assert_eq!(
            scenes.kind(SCENE, Some(2010), 60_000),
            None,
            "in the middle of the mission"
        );
        for other in [None, Some(-1), Some(9001), Some(6000), Some(6020)] {
            assert_eq!(scenes.kind(SCENE, other, 1_100), None, "{other:?}");
        }
        scenes.opened("02_904_NowLoading3", 7);
        scenes.closed(7, 70_000);
        assert_eq!(
            scenes.kind(SCENE, Some(2010), 70_100),
            None,
            "the next part of the mission"
        );
        scenes.opened("02_MissionResult", 9);
        scenes.opened("02_NowLoading_Sortie", 7);
        assert_eq!(
            scenes.kind(SCENE, Some(2020), 80_000),
            Some(Kind::Opening),
            "the next mission"
        );
    }
}
