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
    Arrival,
    /// Another one that belongs to no mission in particular.
    Shared,
    /// A part of the story, at the start of a mission or in the middle of it.
    Story,
}

/// What a scene that has just started is, if it can be told, and no ending could be among its kind.
pub fn kind(number: i32, progress: &Progress) -> Option<Kind> {
    match number / 10_000 {
        10 => Some(Kind::Launch),
        20 => Some(Kind::Arrival),
        // Not all of these are known, so none is skipped where an ending could be among them.
        21..=25 => (!progress.is_at_end()).then_some(Kind::Shared),
        50 | 100.. => (progress.is_in_story() && !progress.is_at_end()).then_some(Kind::Story),
        _ => None,
    }
}

impl Kind {
    pub fn is_wanted(self, config: &Config) -> bool {
        match self {
            Self::Launch | Self::Shared => config.disable_launch_and_return_scenes,
            Self::Arrival => config.disable_arrival_scenes,
            Self::Story => config.disable_mission_scenes,
        }
    }

    /// Whether to skip it also if the game does not let the player do that. In the story there may be a reason for it.
    pub fn is_forced(self) -> bool {
        self != Self::Story
    }
}

/// How long to wait before asking again, in milliseconds, and how often to ask.
const AGAIN: u64 = 50;
const TRIES: u32 = 100;

/// Times the skipping of one scene.
#[derive(Debug)]
pub struct Skip {
    pub number: i32,
    /// If it is to be skipped at all.
    pub kind: Option<Kind>,
    /// It has been on the screen.
    pub shown: bool,
    next: u64,
    left: u32,
}

impl Skip {
    pub fn new(number: i32, kind: Option<Kind>) -> Self {
        let left = if kind.is_some() { TRIES } else { 0 };
        Self {
            number,
            kind,
            shown: false,
            next: 0,
            left,
        }
    }

    /// Whether to ask the game now. `scene` is this one, as it is at the moment. One that is skipped in any case need not
    /// appear first.
    pub fn is_due(&mut self, scene: &Scene, now: u64) -> bool {
        let forced = self.kind.is_some_and(Kind::is_forced);
        let due = (scene.on_screen || forced) && !scene.skipped && self.left > 0 && now >= self.next;
        if due {
            self.next = now + AGAIN;
            self.left -= 1;
        }
        due
    }

    /// Whether it will not be asked about again.
    pub fn is_over(&self) -> bool {
        self.left == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(row: i32) -> Progress {
        let mut progress = Progress::default();
        progress.opened("01_GarageTerminal");
        progress.see(Some(row));
        progress
    }

    #[test]
    fn knows_scenes_that_missions_share() {
        for (number, expected) in [
            (100_000, Some(Kind::Launch)),
            (200_011, Some(Kind::Arrival)),
            (210_001, Some(Kind::Shared)),
            (250_020, Some(Kind::Shared)),
            (0, None),
            (-1, None),
        ] {
            assert_eq!(kind(number, &after(2010)), expected, "{number}");
        }
        assert_eq!(kind(210_001, &after(9001)), Some(Kind::Shared), "in the garage");
    }

    #[test]
    fn leaves_what_could_be_an_ending() {
        let mut progress = after(6010);
        assert_eq!(kind(30_000_030, &progress), Some(Kind::Story), "before the results");
        progress.opened("02_MissionResult");
        // The game forgets the mission, then it cannot be read, and then there is none again.
        for row in [Some(6010), Some(-1), Some(9001), None, Some(-1)] {
            progress.see(row);
            for number in [210_001, 500_000, 60_100_010] {
                assert_eq!(kind(number, &progress), None, "{number} {row:?}");
            }
            assert_eq!(kind(200_011, &progress), Some(Kind::Arrival));
        }
    }

    #[test]
    fn knows_the_story_of_missions_only() {
        for (row, expected) in [
            (2010, Some(Kind::Story)),
            (6000, Some(Kind::Story)),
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
            disable_launch_and_return_scenes: false,
            disable_arrival_scenes: false,
            disable_mission_scenes: false,
            ..Config::default()
        };
        let launch = Config {
            disable_launch_and_return_scenes: true,
            ..none.clone()
        };
        let arrival = Config {
            disable_arrival_scenes: true,
            ..none.clone()
        };
        let story = Config {
            disable_mission_scenes: true,
            ..none.clone()
        };
        let all = [Kind::Launch, Kind::Arrival, Kind::Shared, Kind::Story];
        for (config, expected) in [
            (&none, &[][..]),
            (&launch, &[Kind::Launch, Kind::Shared]),
            (&arrival, &[Kind::Arrival]),
            (&story, &[Kind::Story]),
            (&Config::default(), &all),
        ] {
            let wanted: Vec<_> = all.into_iter().filter(|kind| kind.is_wanted(config)).collect();
            assert_eq!(wanted, expected);
            assert_eq!(config.skips_scenes(), !expected.is_empty());
        }
    }

    const SCENE: Scene = Scene {
        number: 100_000,
        on_screen: true,
        skipped: false,
    };

    /// When it asks, looking every 50 ms from 1000 ms on.
    fn asked(skip: &mut Skip, scene: Scene) -> Vec<u64> {
        let times = (1_000..10_000).step_by(50);
        times.filter(|now| skip.is_due(&scene, *now)).collect()
    }

    const HIDDEN: Scene = Scene {
        on_screen: false,
        ..SCENE
    };

    #[test]
    fn asks_until_the_game_agrees() {
        let mut skip = Skip::new(SCENE.number, Some(Kind::Launch));
        assert!(skip.is_due(&HIDDEN, 1_000), "before it appears");
        assert!(!skip.is_due(&SCENE, 1_040), "asked a moment ago");
        assert!(skip.is_due(&SCENE, 1_050), "the game forgot it");
        let skipped = Scene { skipped: true, ..SCENE };
        assert!(asked(&mut skip, skipped).is_empty());
    }

    #[test]
    fn waits_until_the_game_can_tell_if_the_player_may_skip() {
        let mut skip = Skip::new(SCENE.number, Some(Kind::Story));
        assert!(asked(&mut skip, HIDDEN).is_empty());
        assert!(skip.is_due(&SCENE, 1_000), "as soon as it appears");
    }

    #[test]
    fn gives_up() {
        let mut skip = Skip::new(SCENE.number, Some(Kind::Launch));
        let times = asked(&mut skip, SCENE);
        assert_eq!((times.len(), times[0], times[1]), (100, 1_000, 1_050));
        assert!(skip.is_over());
        assert!(asked(&mut Skip::new(SCENE.number, None), SCENE).is_empty());
    }
}
