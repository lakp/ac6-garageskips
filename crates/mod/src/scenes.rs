//! Skips scenes the way the player's key does.

use crate::log;
use garageskips_core::scenes::{Kind, Scenes};
use garageskips_game::scenes::Player;
use garageskips_game::windows::Event;
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

/// How often to look, and to ask again if the game refused, in milliseconds.
const PAUSE: u64 = 50;
const AGAIN: u64 = 250;
/// How long a scene has to be on the screen before it is skipped.
const SETTLED: u64 = 500;
const MOST_TRIES: u32 = 20;

pub struct Skipper {
    player: Player,
    mission: fn() -> Option<i32>,
    start: Instant,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    scenes: Scenes,
    looked: u64,
    current: Option<Current>,
}

struct Current {
    number: i32,
    kind: Option<Kind>,
    /// When to ask for it to be skipped.
    due: Option<u64>,
    tries: u32,
}

impl Skipper {
    pub fn new(player: Player, mission: fn() -> Option<i32>) -> Self {
        Self {
            player,
            mission,
            start: Instant::now(),
            state: Mutex::default(),
        }
    }

    fn now(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    /// Has to be called for each window that opens or closes.
    pub fn window(&self, event: &Event) {
        let scenes = &mut self.state.lock().unwrap_or_else(PoisonError::into_inner).scenes;
        match event {
            Event::Opened { name, step, .. } => scenes.opened(name, *step),
            Event::Closed { step, .. } => scenes.closed(*step, self.now()),
        }
    }

    /// Has to be called on the game's thread, at least once per frame.
    pub fn frame(&self) {
        let now = self.now();
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if now < state.looked + PAUSE {
            return;
        }
        state.looked = now;
        let Some(scene) = self.player.scene() else {
            state.current = None;
            return;
        };
        if state.current.as_ref().is_none_or(|c| c.number != scene.number) {
            let mission = (self.mission)();
            let kind = state.scenes.kind(scene.number, mission, now);
            log!("SCENE {} in mission {mission:?}: {kind:?}", scene.number);
            state.current = Some(Current {
                number: scene.number,
                kind,
                due: None,
                tries: 0,
            });
        }
        let Some(current) = &mut state.current else { return };
        if current.kind.is_none() || !scene.on_screen || scene.skipped || current.tries == MOST_TRIES {
            return;
        }
        if now < *current.due.get_or_insert(now + SETTLED) {
            return;
        }
        current.due = Some(now + AGAIN);
        current.tries += 1;
        // SAFETY: on the game's thread, and the scene is playing.
        if unsafe { self.player.skip() } {
            log!("SKIPPED scene {}", scene.number);
            current.tries = MOST_TRIES;
        } else if current.tries == MOST_TRIES {
            log!("the game does not let scene {} be skipped", scene.number);
        }
    }
}
