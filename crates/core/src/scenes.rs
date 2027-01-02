//! Decides which real-time scenes are to be skipped, and when. A scene's number is that of its file: `s10_00_0020` is
//! 10000020.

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

/// What a scene that has just started is, if it is one to skip.
pub fn kind(number: i32, progress: &Progress, now: u64) -> Option<Kind> {
    match number / 10_000 {
        10 => Some(Kind::Launch),
        20 => Some(Kind::Arrival),
        // Not all of these are known, so none is skipped where an ending could be among them.
        21..=25 => (!progress.may_end()).then_some(Kind::Shared),
        100.. => (progress.story().is_some() && progress.is_starting(now)).then_some(Kind::Opening),
        _ => None,
    }
}

/// How long a scene has to be on the screen before it is skipped, in milliseconds.
const SETTLED: u64 = 500;
/// How long to wait before asking again, and how often to ask.
const AGAIN: u64 = 250;
const TRIES: u32 = 20;

/// Times the skipping of one scene.
#[derive(Debug)]
pub struct Skip {
    pub number: i32,
    state: State,
}

#[derive(Debug)]
enum State {
    /// To be skipped once it is on the screen.
    Waiting,
    Asking {
        next: u64,
        left: u32,
    },
    /// There is nothing to do, or nothing more.
    Over,
}

impl Skip {
    pub fn new(number: i32, wanted: bool) -> Self {
        let state = if wanted { State::Waiting } else { State::Over };
        Self { number, state }
    }

    /// Whether to ask the game now. `scene` is this one, as it is at the moment.
    pub fn is_due(&mut self, scene: &Scene, now: u64) -> bool {
        if !scene.on_screen || scene.skipped {
            return false;
        }
        match &mut self.state {
            State::Waiting => {
                self.state = State::Asking {
                    next: now + SETTLED,
                    left: TRIES,
                };
                false
            }
            State::Asking { next, .. } if now < *next => false,
            State::Asking { next, left } => {
                *next = now + AGAIN;
                *left -= 1;
                if *left == 0 {
                    self.state = State::Over;
                }
                true
            }
            State::Over => false,
        }
    }

    /// Has to be called once the game has agreed.
    pub fn agreed(&mut self) {
        self.state = State::Over;
    }

    /// Whether it will not be asked about again.
    pub fn is_over(&self) -> bool {
        matches!(self.state, State::Over)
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
            (500_000, None),
            (0, None),
            (-1, None),
            (10_000_010, None),
        ] {
            assert_eq!(kind(number, &after(2010), 0), expected, "{number}");
        }
        assert_eq!(kind(210_001, &after(9001), 0), Some(Kind::Shared), "in the garage");
    }

    #[test]
    fn leaves_what_could_be_an_ending() {
        let mut progress = after(6010);
        // The game forgets the mission, then it cannot be read, and then there is none again.
        for row in [Some(6010), Some(-1), Some(9001), None, Some(-1)] {
            progress.see(row);
            assert_eq!(kind(210_001, &progress, 0), None, "{row:?}");
            assert_eq!(kind(200_011, &progress, 0), Some(Kind::Arrival));
        }
    }

    #[test]
    fn skips_the_opening_of_a_mission() {
        const SCENE: i32 = 10_000_010;
        for (row, expected) in [(2010, Some(Kind::Opening)), (9100, None), (6000, None)] {
            let mut progress = after(row);
            progress.opened("02_NowLoading_Sortie", 7);
            progress.closed(7, 100);
            assert_eq!(kind(SCENE, &progress, 1_100), expected, "{row}");
            assert_eq!(kind(SCENE, &progress, 60_000), None, "in the middle of it");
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
        let mut skip = Skip::new(SCENE.number, true);
        let hidden = Scene {
            on_screen: false,
            ..SCENE
        };
        assert!(asked(&mut skip, hidden).is_empty(), "it is only getting ready");
        assert!(!skip.is_due(&SCENE, 1_000), "it has just appeared");
        assert!(!skip.is_due(&SCENE, 1_450));
        assert!(skip.is_due(&SCENE, 1_500));
        assert!(!skip.is_due(&SCENE, 1_700), "asked a moment ago");
        assert!(skip.is_due(&SCENE, 1_750) && !skip.is_over());
        skip.agreed();
        assert!(asked(&mut skip, SCENE).is_empty());
    }

    #[test]
    fn gives_up() {
        let mut skip = Skip::new(SCENE.number, true);
        let times = asked(&mut skip, SCENE);
        assert_eq!((times.len(), times[0], times[1]), (20, 1_500, 1_750));
        assert!(skip.is_over());
        assert!(asked(&mut Skip::new(SCENE.number, false), SCENE).is_empty());
        let skipped = Scene { skipped: true, ..SCENE };
        assert!(asked(&mut Skip::new(SCENE.number, true), skipped).is_empty());
    }
}
