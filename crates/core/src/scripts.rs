//! Tells which scripts are to change, and how.

use crate::config::Config;
use crate::esd::{Change, Contents};
use crate::{garage, missions};

/// A script that the mod knows how to change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Script {
    Garage,
    Mission,
}

/// What a change is good for, and what to change for it or why that cannot be told.
pub type Finding = (String, Result<Vec<Change>, String>);

impl Script {
    pub const ALL: [Self; 2] = [Self::Garage, Self::Mission];

    /// The one with this name.
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "t001000000" => Some(Self::Garage),
            _ if name.starts_with("t01") => Some(Self::Mission),
            _ => None,
        }
    }

    pub fn is_wanted(self, config: &Config) -> bool {
        match self {
            Self::Garage => config.disable_garage_dialogue || config.disable_garage_delays,
            // A mission may wait for a scene that was skipped.
            Self::Mission => config.skips_scenes(),
        }
    }

    /// What to change for what this script [is wanted](Self::is_wanted) for.
    pub fn findings(self, name: &str, contents: &Contents, config: &Config) -> Vec<Finding> {
        type Changes = fn(&Contents) -> Result<Vec<Change>, String>;
        let garage: [(bool, &str, Changes); 3] = [
            (
                config.disable_garage_dialogue,
                "the garage's voices are skipped",
                garage::voice_changes,
            ),
            (
                config.disable_garage_dialogue,
                "the garage's scenes are skipped",
                garage::scene_changes,
            ),
            (
                config.disable_garage_delays,
                "the garage's pauses are skipped",
                garage::pause_changes,
            ),
        ];
        match self {
            Self::Garage => {
                let wanted = garage.into_iter().filter(|(wanted, ..)| *wanted);
                wanted
                    .map(|(_, what, changes)| (what.into(), changes(contents)))
                    .collect()
            }
            Self::Mission => vec![(
                format!("{name} does not wait for a scene"),
                Ok(missions::wait_changes(contents)),
            )],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_scripts_by_name() {
        for (name, expected) in [
            ("t001000000", Some(Script::Garage)),
            ("t010320000", Some(Script::Mission)),
            ("t000000560", None),
        ] {
            assert_eq!(Script::named(name), expected, "{name}");
        }
    }

    #[test]
    fn changes_missions_only_if_scenes_are_skipped() {
        let mut config = Config::default();
        assert!(Script::ALL.iter().all(|s| s.is_wanted(&config)));
        config.keep_scenes();
        assert!(!Script::Mission.is_wanted(&config) && Script::Garage.is_wanted(&config));
        config.disable_garage_dialogue = false;
        assert!(Script::Garage.is_wanted(&config), "for the delays");
        config.disable_garage_delays = false;
        assert!(!Script::Garage.is_wanted(&config));
    }
}
