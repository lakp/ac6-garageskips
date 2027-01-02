//! Decides which real-time scenes are to be skipped, and when. A scene's number is that of its file: `s10_00_0020` is
//! 10000020.

use crate::config::Config;
use crate::progress::Progress;

/// The scene that is playing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scene {
    pub number: i32,
    /// Before that it is only getting ready.
    pub on_screen: bool,
    /// It was skipped already, by the player or the mod.
    pub skipped: bool,
}

/// What a scene shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The AC leaves the garage.
    Launch,
    /// It arrives for a sortie.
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
        21..=25 => (!progress.may_end()).then_some(Kind::Shared),
        50 | 100.. => progress.story().map(|_| Kind::Story),
        _ => None,
    }
}

impl Kind {
    pub fn is_wanted(self, config: &Config) -> bool {
        match self {
            Self::Launch | Self::Arrival | Self::Shared => config.disable_launch_and_return_scenes,
            Self::Story => config.disable_mission_scenes,
        }
    }

    /// Whether to skip it also if the game does not let the player do that. In the story there may be a reason for it.
    pub fn is_forced(self) -> bool {
        self != Self::Story
    }
}

/// How long to wait before asking again, in milliseconds, and how often to ask.
const AGAIN: u64 = 250;
const TRIES: u32 = 20;

/// Times the skipping of one scene.
#[derive(Debug)]
pub struct Skip {
    pub number: i32,
    /// If it is to be skipped at all.
    pub kind: Option<Kind>,
    next: u64,
    left: u32,
}

impl Skip {
    pub fn new(number: i32, kind: Option<Kind>) -> Self {
        let left = if kind.is_some() { TRIES } else { 0 };
        Self {
            number,
            kind,
            next: 0,
            left,
        }
    }

    /// Whether to ask the game now. `scene` is this one, as it is at the moment.
    pub fn is_due(&mut self, scene: &Scene, now: u64) -> bool {
        let due = scene.on_screen && !scene.skipped && self.left > 0 && now >= self.next;
        if due {
            self.next = now + AGAIN;
            self.left -= 1;
        }
        due
    }

    /// Has to be called once the game has agreed.
    pub fn agreed(&mut self) {
        self.left = 0;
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
        progress.opened("01_GarageTerminal", 1);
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
        for (row, expected) in [(2010, Some(Kind::Story)), (9100, None), (9001, None), (6000, None)] {
            for number in [500_000, 10_000_020, 41_100_000] {
                assert_eq!(kind(number, &after(row)), expected, "{number} {row}");
            }
        }
    }

    #[test]
    fn each_setting_skips_its_own_kind() {
        let only_story = Config {
            disable_launch_and_return_scenes: false,
            ..Config::default()
        };
        let all_but_story = Config {
            disable_mission_scenes: false,
            ..Config::default()
        };
        for kind in [Kind::Launch, Kind::Arrival, Kind::Shared, Kind::Story] {
            assert!(kind.is_wanted(&Config::default()));
            assert_eq!(kind.is_wanted(&only_story), kind == Kind::Story);
            assert_eq!(kind.is_wanted(&all_but_story), kind != Kind::Story);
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

    #[test]
    fn asks_until_the_game_agrees() {
        let mut skip = Skip::new(SCENE.number, Some(Kind::Launch));
        let hidden = Scene {
            on_screen: false,
            ..SCENE
        };
        assert!(asked(&mut skip, hidden).is_empty(), "it is only getting ready");
        assert!(skip.is_due(&SCENE, 1_000), "as soon as it appears");
        assert!(!skip.is_due(&SCENE, 1_200), "asked a moment ago");
        assert!(skip.is_due(&SCENE, 1_250) && !skip.is_over());
        skip.agreed();
        assert!(skip.is_over() && asked(&mut skip, SCENE).is_empty());
    }

    #[test]
    fn gives_up() {
        let mut skip = Skip::new(SCENE.number, Some(Kind::Launch));
        let times = asked(&mut skip, SCENE);
        assert_eq!((times.len(), times[0], times[1]), (20, 1_000, 1_250));
        assert!(skip.is_over());
        assert!(asked(&mut Skip::new(SCENE.number, None), SCENE).is_empty());
        let skipped = Scene { skipped: true, ..SCENE };
        assert!(asked(&mut Skip::new(SCENE.number, Some(Kind::Launch)), skipped).is_empty());
    }
}
