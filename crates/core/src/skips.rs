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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hidden {
    UnlockMessage(i32),
    Tutorial(i32),
    Briefing,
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
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn popup(name: &str, row: Option<i32>) -> Opening<'_> {
        Opening { name, parent: 0, row }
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
        };
        let mut skips = Skips::new(Config::default());
        assert_eq!(skips.hides(&from(0x110)), None, "no list yet");
        skips.opened("02_Mission_Top", 0x100);
        skips.opened("02_Mission_Preparing", 0x200);
        assert_eq!(skips.hides(&from(0x110)), Some(Hidden::Briefing));
        assert_eq!(skips.hides(&from(0x210)), None, "watched from the sortie screen");
        skips.opened("02_Mission_Preparing", 0x100);
        assert_eq!(
            skips.hides(&from(0x110)),
            None,
            "the sortie screen took the list's place"
        );
    }
}
