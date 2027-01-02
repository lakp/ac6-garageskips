//! Decides which windows are not to open.

use crate::config::Config;

/// A window that is about to open.
#[derive(Clone, Copy, Debug)]
pub struct Opening<'a> {
    pub name: &'a str,
    /// The object it belongs to.
    pub parent: u64,
    /// The row of `TutorialParam`, if it is a tutorial or an unlock message.
    pub row: Option<i32>,
    /// What kind of reward it shows, if it is a reward popup.
    pub reward: Option<i32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hidden {
    UnlockMessage(i32),
    Tutorial(i32),
    Briefing,
    /// With the row of the mission it follows.
    Movie(i32),
    Part,
    Blueprint,
    Emblem,
    DataLog,
}

/// The menus to pick a mission from, which start briefings by themselves.
const LISTS: [&str; 3] = ["02_Mission_Top", "02_FreeMission_Top", "02_TrainingMission_Top"];
/// Where in a window the object is that it hands to others as their parent.
const AS_PARENT: u64 = 0x10;
/// Windows that mean no mission is going on, and none has just ended.
const ELSEWHERE: [&str; 3] = ["01_GarageTerminal", "01_GarageTopMenu", "05_000_Title"];

/// Whether a row of `MissionParam` is a mission of the story. The rest are the garage, training and the arena.
pub(crate) fn is_story(mission: i32) -> bool {
    (2000..9000).contains(&mission)
}

/// Whether an ending follows a mission: Shut Down the Closure Satellites, Bring Down the Xylem, and Coral Release.
pub(crate) fn has_ending(mission: i32) -> bool {
    (6000..7000).contains(&mission)
}

#[derive(Debug)]
pub struct Skips {
    config: Config,
    /// The mission list that opened last.
    list: Option<u64>,
    /// The mission that is going on, or has just ended.
    mission: Option<i32>,
}

impl Skips {
    pub fn new(config: Config) -> Self {
        Self {
            config,
            list: None,
            mission: None,
        }
    }

    /// Has to be called for each window that has opened, with the row of the current mission as the game has it.
    pub fn opened(&mut self, name: &str, window: u64, mission: Option<i32>) {
        match mission {
            _ if ELSEWHERE.contains(&name) => self.mission = None,
            Some(row) if is_story(row) => self.mission = Some(row),
            // The game may forget the mission before its movie comes.
            Some(_) => {}
            // Without knowing it, an ending could be taken for another movie.
            None => self.mission = None,
        }
        if LISTS.contains(&name) {
            self.list = Some(window);
        } else if self.list == Some(window) {
            // The list is gone, and something else is in its place.
            self.list = None;
        }
    }

    /// Why this window is not to open, or `None` if it may.
    pub fn hides(&self, opening: &Opening<'_>) -> Option<Hidden> {
        let config = &self.config;
        match opening.name {
            "02_Tutorial_Modal" | "02_Tutorial_Toast" => match opening.row? {
                row @ 2_100_000..2_200_000 => config.disable_unlock_messages.then_some(Hidden::UnlockMessage(row)),
                row @ 1_000_000..2_100_000 => config.disable_tutorials.then_some(Hidden::Tutorial(row)),
                _ => None,
            },
            "01_MovieForBriefing" => {
                let by_itself = self.list.is_some_and(|list| list + AS_PARENT == opening.parent);
                (by_itself && config.disable_mission_briefings).then_some(Hidden::Briefing)
            }
            "01_Movie" => {
                let mission = self.mission.filter(|m| !has_ending(*m))?;
                config.disable_story_movies.then_some(Hidden::Movie(mission))
            }
            "02_GotReward" => match opening.reward? {
                1 => config.disable_part_notifications.then_some(Hidden::Part),
                2 => config.disable_blueprint_notifications.then_some(Hidden::Blueprint),
                3 => config.disable_emblem_notifications.then_some(Hidden::Emblem),
                _ => None,
            },
            "02_ArchiveDialog" => config.disable_data_log_notifications.then_some(Hidden::DataLog),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn popup(name: &str, row: Option<i32>) -> Opening<'_> {
        Opening {
            name,
            parent: 0,
            row,
            reward: None,
        }
    }

    #[test]
    fn hides_movies_but_no_endings() {
        let movie = popup("01_Movie", Some(2000));
        let mut skips = Skips::new(Config::default());
        assert_eq!(skips.hides(&movie), None, "no mission yet");
        skips.opened("02_MissionResult", 0x100, Some(2010));
        assert_eq!(skips.hides(&movie), Some(Hidden::Movie(2010)));
        skips.opened("01_060_Caption", 0x200, Some(-1));
        assert_eq!(skips.hides(&movie), Some(Hidden::Movie(2010)), "the results are over");
        for ending in [6000, 6010, 6020] {
            skips.opened("02_MissionResult", 0x100, Some(ending));
            assert_eq!(skips.hides(&movie), None, "{ending}");
        }
        skips.opened("02_MissionResult", 0x100, Some(3011));
        skips.opened("02_904_NowLoading3", 0x100, None);
        assert_eq!(skips.hides(&movie), None, "the mission cannot be told");
        skips.opened("02_MissionResult", 0x100, Some(3011));
        skips.opened("01_GarageTerminal", 0x100, Some(9001));
        assert_eq!(skips.hides(&movie), None, "in the garage");
        let mut off = Skips::new(Config {
            disable_story_movies: false,
            ..Config::default()
        });
        off.opened("02_MissionResult", 0x100, Some(2010));
        assert_eq!(off.hides(&movie), None);
    }

    #[test]
    fn tells_rewards_apart() {
        let hidden = |config: Config| {
            let skips = Skips::new(config);
            let reward = |kind| Opening {
                reward: Some(kind),
                ..popup("02_GotReward", None)
            };
            (0..6).filter_map(|kind| skips.hides(&reward(kind))).collect::<Vec<_>>()
        };
        assert_eq!(hidden(Config::default()), [Hidden::Blueprint, Hidden::Emblem]);
        let parts = Config {
            disable_part_notifications: true,
            disable_blueprint_notifications: false,
            disable_emblem_notifications: false,
            ..Config::default()
        };
        assert_eq!(hidden(parts), [Hidden::Part]);
        let log = popup("02_ArchiveDialog", None);
        assert_eq!(Skips::new(Config::default()).hides(&log), Some(Hidden::DataLog));
    }

    #[test]
    fn each_setting_hides_its_own_kind() {
        let unlock = popup("02_Tutorial_Modal", Some(2_103_000));
        let menu = popup("02_Tutorial_Modal", Some(2_001_100));
        let hint = popup("02_Tutorial_Toast", Some(1_500_001));
        let all = Skips::new(Config::default());
        assert_eq!(all.hides(&unlock), Some(Hidden::UnlockMessage(2_103_000)));
        assert_eq!(all.hides(&menu), Some(Hidden::Tutorial(2_001_100)));
        assert_eq!(all.hides(&hint), Some(Hidden::Tutorial(1_500_001)));
        let only_unlocks = Skips::new(Config {
            disable_tutorials: false,
            ..Config::default()
        });
        assert!(only_unlocks.hides(&unlock).is_some() && only_unlocks.hides(&menu).is_none());
        let only_tutorials = Skips::new(Config {
            disable_unlock_messages: false,
            ..Config::default()
        });
        assert!(only_tutorials.hides(&unlock).is_none() && only_tutorials.hides(&menu).is_some());
    }

    #[test]
    fn leaves_what_it_does_not_know() {
        let skips = Skips::new(Config::default());
        for opening in [
            popup("02_Tutorial_Modal", None),
            popup("02_Tutorial_Modal", Some(7)),
            popup("02_Tutorial_List", Some(2_001_100)),
            popup("02_GotReward", Some(2_103_000)),
            popup("01_Movie", None),
        ] {
            assert_eq!(skips.hides(&opening), None, "{opening:?}");
        }
    }

    #[test]
    fn hides_only_briefings_from_the_list() {
        let from = |parent| Opening {
            name: "01_MovieForBriefing",
            parent,
            row: None,
            reward: None,
        };
        let mut skips = Skips::new(Config::default());
        assert_eq!(skips.hides(&from(0x110)), None, "no list yet");
        skips.opened("02_Mission_Top", 0x100, None);
        skips.opened("02_Mission_Preparing", 0x200, None);
        assert_eq!(skips.hides(&from(0x110)), Some(Hidden::Briefing));
        assert_eq!(skips.hides(&from(0x210)), None, "watched from the sortie screen");
        skips.opened("02_Mission_Preparing", 0x100, None);
        assert_eq!(
            skips.hides(&from(0x110)),
            None,
            "the sortie screen took the list's place"
        );
    }
}
