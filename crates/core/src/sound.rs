//! Turns the game's sound on early. While a loading screen covers the world, the game keeps the volume at 0, and fades it
//! in once the world appears. Voices start earlier than that if the scene before them was skipped.

/// How long the sound may be on before the world appears, in milliseconds. That takes about one second.
const LONGEST: u64 = 5_000;
const ON: f32 = 1.0;

/// Decides what becomes of the volume that the game sets.
#[derive(Debug, Default)]
pub struct Early {
    /// When it was asked for, until the world appears.
    since: Option<u64>,
    /// The volume was turned up already.
    is_on: bool,
}

/// What to do instead of what the game wants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Volume {
    /// Nothing else.
    AsTheGame,
    TurnOn,
    /// It is on already.
    Leave,
}

impl Early {
    /// Has the sound turned on from now on, until the world appears. The time is in milliseconds.
    pub fn start(&mut self, now: u64) {
        *self = Self {
            since: Some(now),
            is_on: false,
        };
    }

    /// Has to be called with each volume that the game sets, which it does in every frame while the world is covered.
    pub fn set(&mut self, volume: f32, now: u64) -> Volume {
        if self.since.is_none_or(|since| now.saturating_sub(since) >= LONGEST) {
            self.since = None;
            return Volume::AsTheGame;
        }
        if volume >= ON {
            // The world appears.
            self.since = None;
        }
        if std::mem::replace(&mut self.is_on, true) {
            Volume::Leave
        } else {
            Volume::TurnOn
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_nothing_unless_asked() {
        let mut early = Early::default();
        assert_eq!(early.set(0.0, 0), Volume::AsTheGame);
        assert_eq!(early.set(1.0, 10), Volume::AsTheGame);
    }

    #[test]
    fn is_on_until_the_world_appears() {
        let mut early = Early::default();
        early.start(1_000);
        assert_eq!(early.set(0.0, 1_010), Volume::TurnOn);
        assert_eq!(early.set(0.0, 1_020), Volume::Leave, "once is enough");
        assert_eq!(early.set(1.0, 2_100), Volume::Leave);
        assert_eq!(early.set(0.0, 2_200), Volume::AsTheGame, "the next loading screen");
    }

    #[test]
    fn turns_it_on_at_once_if_the_world_appears_first() {
        let mut early = Early::default();
        early.start(1_000);
        assert_eq!(early.set(1.0, 1_005), Volume::TurnOn);
    }

    #[test]
    fn gives_up_if_the_world_does_not_appear() {
        let mut early = Early::default();
        early.start(1_000);
        assert_eq!(early.set(0.0, 6_000), Volume::AsTheGame);
    }
}
