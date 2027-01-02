//! Applies the settings while the game runs.

use crate::log;
use crate::voices;
use garageskips_core::config::Config;
use garageskips_core::memory::Memory;
use garageskips_core::progress::Progress;
use garageskips_core::scenes::{self, Skip};
use garageskips_core::skips::{Hidden, Opening, Skips};
use garageskips_core::watch::{Muter, Verdict};
use garageskips_game::locate;
use garageskips_game::process::Process;
use garageskips_game::scenes::Player;
use garageskips_game::windows::{Event, Handler};
use std::time::Instant;

/// How often to look for a scene, in milliseconds.
const PAUSE: u64 = 50;
/// How often to log that the same thing was hidden.
const LOGGED: u32 = 20;

/// Gets each window that opens or closes.
pub type Record = Box<dyn FnMut(&Event) + Send>;

pub struct Session {
    start: Instant,
    progress: Progress,
    skips: Skips,
    hidden: Muter<Hidden>,
    /// If scenes are to be skipped.
    player: Option<Player>,
    /// When a scene was last looked for, and the one that is playing.
    looked: u64,
    scene: Option<Skip>,
    record: Option<Record>,
}

/// Row of the current mission in `MissionParam`. Without a mission it is -1, and the garage has a row too.
fn mission() -> Option<i32> {
    const CURRENT_MISSION: u64 = 0x24;
    Process.i32(locate::singleton("CSEventState")? + CURRENT_MISSION)
}

impl Session {
    pub fn new(config: &Config, player: Option<Player>, record: Option<Record>) -> Self {
        Self {
            start: Instant::now(),
            progress: Progress::default(),
            skips: Skips::new(config.clone()),
            hidden: Muter::new(LOGGED),
            player,
            looked: 0,
            scene: None,
            record,
        }
    }

    /// In milliseconds.
    fn now(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    /// Skips the scene that is playing, if it is one to skip, the way the player's key does.
    fn skip_scene(&mut self) {
        let now = self.now();
        let Some(player) = self.player.as_ref().filter(|_| now >= self.looked + PAUSE) else {
            return;
        };
        self.looked = now;
        let Some(scene) = player.scene() else {
            self.scene = None;
            return;
        };
        let progress = &mut self.progress;
        let playing = self.scene.take().filter(|s| s.number == scene.number);
        let skip = self.scene.insert(playing.unwrap_or_else(|| {
            let mission = mission();
            progress.see(mission);
            let kind = scenes::kind(scene.number, progress, now);
            log!("SCENE {} in mission {mission:?}: {kind:?}", scene.number);
            Skip::new(scene.number, kind.is_some())
        }));
        if !skip.is_due(&scene, now) {
            return;
        }
        // SAFETY: on the game's thread, and the scene is playing.
        if unsafe { player.skip() } {
            log!("SKIPPED scene {}", scene.number);
            skip.agreed();
        } else if skip.is_over() {
            log!("the game does not let scene {} be skipped", scene.number);
        }
    }
}

impl Handler for Session {
    fn frame(&mut self) {
        voices::apply();
        self.skip_scene();
    }

    fn refuses(&mut self, opening: &Opening<'_>) -> bool {
        let Some(hidden) = self.skips.hides(opening, &self.progress) else {
            return false;
        };
        if self.hidden.check(hidden) != Verdict::Skip {
            log!("HIDDEN {} {hidden:?}", opening.name);
        }
        true
    }

    fn changed(&mut self, event: &Event) {
        match event {
            Event::Opened { name, step, window, .. } => {
                let mission = mission();
                if matches!(&name[..], "02_MissionResult" | "01_Movie") {
                    log!("MISSION {mission:?} when {name} opened");
                }
                self.progress.see(mission);
                self.progress.opened(name, *step);
                self.skips.opened(name, *window);
            }
            Event::Closed { step, .. } => self.progress.closed(*step, self.now()),
        }
        if let Some(record) = &mut self.record {
            record(event);
        }
    }
}
