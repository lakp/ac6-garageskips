//! Decides which windows are not to open.

use crate::config::Config;
use crate::progress::Progress;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hidden {
    UnlockMessage(i32),
    Tutorial(i32),
    Briefing,
    /// After a mission. Endings too.
    Movie,
    /// They start and stop a movie and music of their own, so nothing is left without the window.
    Credits,
    Part,
    Blueprint,
    Emblem,
    OstChips,
    LoghuntRank,
    DataLog,
}

impl Hidden {
    /// Whether the window has a movie, which plays without it too.
    pub fn has_movie(self) -> bool {
        matches!(self, Self::Movie | Self::Briefing)
    }
}

/// The menus to pick a mission from, which start briefings by themselves.
const LISTS: [&str; 3] = ["02_Mission_Top", "02_FreeMission_Top", "02_TrainingMission_Top"];
/// Where in a window the object is that it hands to others as their parent.
const AS_PARENT: u64 = 0x10;

#[derive(Debug)]
pub struct Skips {
    config: Config,
    /// The mission list that opened last.
    list: Option<u64>,
}

impl Skips {
    pub fn new(config: Config) -> Self {
        Self { config, list: None }
    }

    /// Has to be called for each window that has opened.
    pub fn opened(&mut self, name: &str, window: u64) {
        if LISTS.contains(&name) {
            self.list = Some(window);
        } else if self.list == Some(window) {
            // The list is gone, and something else is in its place.
            self.list = None;
        }
    }

    /// Why this window is not to open, or `None` if it may.
    pub fn hides(&self, opening: &Opening<'_>, progress: &Progress) -> Option<Hidden> {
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
            "01_Movie" => (progress.in_story() && config.disable_story_movies).then_some(Hidden::Movie),
            "05_StaffRoll" => (progress.in_story() && config.disable_story_movies).then_some(Hidden::Credits),
            "02_GotReward" => match opening.reward? {
                1 => config.disable_part_notifications.then_some(Hidden::Part),
                2 => config.disable_blueprint_notifications.then_some(Hidden::Blueprint),
                3 => config.disable_emblem_notifications.then_some(Hidden::Emblem),
                4 => config.disable_ost_notifications.then_some(Hidden::OstChips),
                5 => config.disable_loghunt_notifications.then_some(Hidden::LoghuntRank),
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

    /// Outside of any mission.
    fn hides(skips: &Skips, opening: &Opening<'_>) -> Option<Hidden> {
        skips.hides(opening, &Progress::default())
    }

    #[test]
    fn hides_movies_of_the_story_and_credits() {
        let movie = popup("01_Movie", Some(2000));
        let credits = popup("05_StaffRoll", None);
        let skips = Skips::new(Config::default());
        let off = Skips::new(Config {
            disable_story_movies: false,
            ..Config::default()
        });
        for row in [2010, 6010] {
            let mut progress = Progress::default();
            assert_eq!(skips.hides(&movie, &progress), None, "no mission came before it");
            progress.see(Some(row));
            assert_eq!(skips.hides(&movie, &progress), Some(Hidden::Movie), "{row}");
            assert_eq!(skips.hides(&credits, &progress), Some(Hidden::Credits), "{row}");
            assert!(off.hides(&movie, &progress).is_none() && off.hides(&credits, &progress).is_none());
        }
    }

    #[test]
    fn tells_rewards_apart() {
        let hidden = |config: Config| {
            let skips = Skips::new(config);
            let reward = |kind| Opening {
                reward: Some(kind),
                ..popup("02_GotReward", None)
            };
            (0..7)
                .filter_map(|kind| hides(&skips, &reward(kind)))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            hidden(Config::default()),
            [Hidden::Blueprint, Hidden::Emblem, Hidden::OstChips, Hidden::LoghuntRank]
        );
        let parts = Config {
            disable_part_notifications: true,
            disable_blueprint_notifications: false,
            disable_emblem_notifications: false,
            disable_ost_notifications: false,
            disable_loghunt_notifications: false,
            ..Config::default()
        };
        assert_eq!(hidden(parts), [Hidden::Part]);
        let log = popup("02_ArchiveDialog", None);
        assert_eq!(hides(&Skips::new(Config::default()), &log), Some(Hidden::DataLog));
    }

    #[test]
    fn each_setting_hides_its_own_kind() {
        let unlock = popup("02_Tutorial_Modal", Some(2_103_000));
        let menu = popup("02_Tutorial_Modal", Some(2_001_100));
        let hint = popup("02_Tutorial_Toast", Some(1_500_001));
        let all = Skips::new(Config::default());
        assert_eq!(hides(&all, &unlock), Some(Hidden::UnlockMessage(2_103_000)));
        assert_eq!(hides(&all, &menu), Some(Hidden::Tutorial(2_001_100)));
        assert_eq!(hides(&all, &hint), Some(Hidden::Tutorial(1_500_001)));
        let only_unlocks = Skips::new(Config {
            disable_tutorials: false,
            ..Config::default()
        });
        assert!(hides(&only_unlocks, &unlock).is_some() && hides(&only_unlocks, &menu).is_none());
        let only_tutorials = Skips::new(Config {
            disable_unlock_messages: false,
            ..Config::default()
        });
        assert!(hides(&only_tutorials, &unlock).is_none() && hides(&only_tutorials, &menu).is_some());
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
            assert_eq!(hides(&skips, &opening), None, "{opening:?}");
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
        assert_eq!(hides(&skips, &from(0x110)), None, "no list yet");
        skips.opened("02_Mission_Top", 0x100);
        skips.opened("02_Mission_Preparing", 0x200);
        assert_eq!(hides(&skips, &from(0x110)), Some(Hidden::Briefing));
        assert_eq!(hides(&skips, &from(0x210)), None, "watched from the sortie screen");
        skips.opened("02_Mission_Preparing", 0x100);
        assert_eq!(
            hides(&skips, &from(0x110)),
            None,
            "the sortie screen took the list's place"
        );
    }
}
