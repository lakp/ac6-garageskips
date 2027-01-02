//! Decides which real-time scenes are to be skipped, and when. A scene's number is that of its file: `s10_00_0020` is
//! 10000020.

use crate::config::Config;
use crate::progress::Progress;

/// The scene that is playing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scene {
    pub number: i32,
    /// Before that it is only getting ready, and the game covers the screen.
    pub on_screen: bool,
    /// It was skipped already, by the player or the mod.
    pub skipped: bool,
}

/// What a scene shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The AC leaves the garage.
    Launch,
    /// It starts up at the beginning of a sortie.
    Startup,
    /// An arena fight opens. Its music starts with this, so it has to appear. The player may never skip it.
    Arena,
    /// Another one that belongs to no mission in particular.
    Shared,
    /// A part of the story, at the start of a mission, in the middle of it, or after it.
    Story,
    /// The same in a mission with an ending, which may be one of its scenes.
    Finale,
}

/// What a scene that has just started is, if it can be told.
pub fn kind(number: i32, progress: &Progress) -> Option<Kind> {
    match number / 10_000 {
        10 => Some(Kind::Launch),
        20 => Some(Kind::Startup),
        23 | 24 => Some(Kind::Arena),
        21..=25 => Some(Kind::Shared),
        // Not all of these are known.
        26.. if progress.in_finale() => Some(Kind::Finale),
        26.. => progress.in_story().then_some(Kind::Story),
        _ => None,
    }
}

impl Kind {
    pub fn is_wanted(self, config: &Config) -> bool {
        match self {
            Self::Launch | Self::Arena | Self::Shared => config.disable_launch_scenes,
            Self::Startup => config.disable_startup_scenes,
            Self::Story | Self::Finale => config.disable_mission_scenes,
        }
    }
}

/// How to skip a scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// End it, whether the player may skip it or not.
    End {
        /// Turn the sound on too: the game would do that only once the scene or the world appears, and voices start before.
        sound: bool,
    },
    /// Ask the game, which agrees only if the player may skip it. There may be a reason for that.
    Ask,
}

/// What is still to be done about one scene.
#[derive(Debug)]
pub struct Skip(Option<Kind>);

impl Skip {
    /// `kind` is what it is, if it is to be skipped at all.
    pub fn new(kind: Option<Kind>) -> Self {
        Self(kind)
    }

    /// What to do now. `scene` is this one, as it is at the moment. Each is acted on once: the game decides whether the player
    /// may skip a scene when it makes it, so its answer stays the same.
    pub fn next(&mut self, scene: &Scene) -> Option<Action> {
        let action = match self.0? {
            // The game cannot tell before that whether the player may skip it.
            Kind::Arena | Kind::Story | Kind::Finale if !scene.on_screen => return None,
            Kind::Story => Action::Ask,
            Kind::Startup => Action::End {
                sound: !scene.on_screen,
            },
            Kind::Launch | Kind::Arena | Kind::Shared | Kind::Finale => Action::End { sound: false },
        };
        self.0 = None;
        (!scene.skipped).then_some(action)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(row: i32) -> Progress {
        let mut progress = Progress::default();
        progress.see(Some(row));
        progress
    }

    #[test]
    fn knows_scenes_that_missions_share() {
        for (number, expected) in [
            (100_000, Some(Kind::Launch)),
            (200_011, Some(Kind::Startup)),
            (210_001, Some(Kind::Shared)),
            (230_000, Some(Kind::Arena)),
            (240_500, Some(Kind::Arena)),
            (250_020, Some(Kind::Shared)),
            (0, None),
            (-1, None),
        ] {
            assert_eq!(kind(number, &after(2010)), expected, "{number}");
        }
        assert_eq!(kind(210_001, &after(9001)), Some(Kind::Shared), "in the garage");
    }

    #[test]
    fn knows_endings() {
        let mut progress = after(6010);
        assert_eq!(kind(20_200_070, &progress), Some(Kind::Finale), "before the results");
        progress.opened("02_MissionResult");
        // The game forgets the mission, and then it cannot be read.
        for row in [Some(6010), Some(-1), Some(9001), None] {
            progress.see(row);
            for number in [500_000, 900_000, 60_100_010] {
                assert_eq!(kind(number, &progress), Some(Kind::Finale), "{number} {row:?}");
            }
        }
        progress.opened("01_GarageTerminal");
        assert_eq!(kind(60_100_010, &progress), None);
    }

    #[test]
    fn knows_the_story_of_missions_only() {
        for (row, expected) in [
            (2010, Some(Kind::Story)),
            (6000, Some(Kind::Finale)),
            (9100, None),
            (9001, None),
        ] {
            for number in [500_000, 10_000_020, 41_100_000] {
                assert_eq!(kind(number, &after(row)), expected, "{number} {row}");
            }
        }
    }

    #[test]
    fn each_setting_skips_its_own_kind() {
        let none = Config {
            disable_launch_scenes: false,
            disable_startup_scenes: false,
            disable_mission_scenes: false,
            ..Config::default()
        };
        let launch = Config {
            disable_launch_scenes: true,
            ..none.clone()
        };
        let startup = Config {
            disable_startup_scenes: true,
            ..none.clone()
        };
        let story = Config {
            disable_mission_scenes: true,
            ..none.clone()
        };
        let all = [
            Kind::Launch,
            Kind::Startup,
            Kind::Arena,
            Kind::Shared,
            Kind::Story,
            Kind::Finale,
        ];
        for (config, expected) in [
            (&none, &[][..]),
            (&launch, &[Kind::Launch, Kind::Arena, Kind::Shared]),
            (&startup, &[Kind::Startup]),
            (&story, &[Kind::Story, Kind::Finale]),
            (&Config::default(), &all),
        ] {
            let wanted: Vec<_> = all.into_iter().filter(|kind| kind.is_wanted(config)).collect();
            assert_eq!(wanted, expected);
            assert_eq!(config.skips_scenes(), !expected.is_empty());
        }
    }

    const READY: Scene = Scene {
        number: 100_000,
        on_screen: false,
        skipped: false,
    };
    const SHOWN: Scene = Scene {
        on_screen: true,
        ..READY
    };

    #[test]
    fn ends_scenes_before_they_appear() {
        for kind in [Kind::Launch, Kind::Startup, Kind::Shared] {
            let mut skip = Skip::new(Some(kind));
            let sound = kind == Kind::Startup;
            assert_eq!(skip.next(&READY), Some(Action::End { sound }), "{kind:?}");
            assert_eq!(skip.next(&READY), None, "once is enough");
            let late = Skip::new(Some(kind)).next(&SHOWN);
            assert_eq!(
                late,
                Some(Action::End { sound: false }),
                "the game has turned the sound on"
            );
        }
    }

    #[test]
    fn asks_once_the_game_can_tell() {
        let mut skip = Skip::new(Some(Kind::Story));
        assert_eq!(skip.next(&READY), None);
        assert_eq!(skip.next(&SHOWN), Some(Action::Ask), "as soon as it appears");
        assert_eq!(skip.next(&SHOWN), None, "the answer stays the same");
    }

    #[test]
    fn ends_some_once_they_appear_without_asking() {
        for kind in [Kind::Arena, Kind::Finale] {
            let mut skip = Skip::new(Some(kind));
            assert_eq!(skip.next(&READY), None, "{kind:?}");
            assert_eq!(skip.next(&SHOWN), Some(Action::End { sound: false }));
            assert_eq!(skip.next(&SHOWN), None);
        }
    }

    #[test]
    fn leaves_what_is_not_wanted_or_skipped_already() {
        assert_eq!(Skip::new(None).next(&SHOWN), None);
        let skipped = Scene { skipped: true, ..SHOWN };
        assert_eq!(Skip::new(Some(Kind::Story)).next(&skipped), None);
    }
}
