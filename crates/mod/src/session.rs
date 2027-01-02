//! Applies the settings while the game runs.

use crate::log;
use crate::scripts;
use garageskips_core::config::Config;
use garageskips_core::memory::Memory;
use garageskips_core::movies::Stop;
use garageskips_core::progress::Progress;
use garageskips_core::scenes::{self, Kind, Skip};
use garageskips_core::skips::{Hidden, Opening, Skips};
use garageskips_core::watch::{Muter, Verdict};
use garageskips_game::locate;
use garageskips_game::movies;
use garageskips_game::process::Process;
use garageskips_game::scenes as real_time;
use garageskips_game::windows::{Event, Handler};
use std::time::Instant;

/// How often to look for scenes and movies, in milliseconds.
const PAUSE: u64 = 10;
/// How often to log that the same thing was hidden.
const LOGGED: u32 = 20;

/// Gets each window that opens or closes.
pub type Record = Box<dyn FnMut(&Event) + Send>;

/// What plays scenes and movies in the game, as far as it was found.
pub struct Players {
    pub scenes: Option<real_time::Player>,
    pub movies: Option<movies::Player>,
}

pub struct Session {
    start: Instant,
    config: Config,
    progress: Progress,
    skips: Skips,
    hidden: Muter<Hidden>,
    players: Players,
    /// When scenes and movies were last looked for.
    looked: u64,
    /// The scene that is playing.
    scene: Option<Skip>,
    /// The movie of a window that was hidden, until it has stopped.
    movie: Option<Stop>,
    record: Option<Record>,
}

/// Row of the current mission in `MissionParam`. Without a mission it is -1, and the garage has a row too.
fn mission() -> Option<i32> {
    const CURRENT_MISSION: u64 = 0x24;
    Process.i32(locate::singleton("CSEventState")? + CURRENT_MISSION)
}

impl Session {
    pub fn new(config: &Config, players: Players, record: Option<Record>) -> Self {
        Self {
            start: Instant::now(),
            config: config.clone(),
            progress: Progress::default(),
            skips: Skips::new(config.clone()),
            hidden: Muter::new(LOGGED),
            players,
            looked: 0,
            scene: None,
            movie: None,
            record,
        }
    }

    /// In milliseconds.
    fn now(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    /// Skips the scene that is playing, if it is one to skip.
    fn skip_scene(&mut self, now: u64) {
        let Some(player) = &self.players.scenes else { return };
        let scene = player.scene();
        let playing = match self.scene.take() {
            Some(before) if scene.is_none_or(|scene| scene.number != before.number) => {
                log!("SCENE {} is over", before.number);
                None
            }
            before => before,
        };
        let Some(scene) = scene else { return };
        let (progress, config) = (&mut self.progress, &self.config);
        let skip = self.scene.insert(playing.unwrap_or_else(|| {
            let mission = mission();
            progress.see(mission);
            let kind = scenes::kind(scene.number, progress);
            log!("SCENE {} in mission {mission:?}: {kind:?}", scene.number);
            Skip::new(scene.number, kind.filter(|kind| kind.is_wanted(config)))
        }));
        if scene.on_screen && !skip.shown {
            skip.shown = true;
            log!("SCENE {} is on the screen", scene.number);
        }
        if !skip.is_due(&scene, now) {
            return;
        }
        if !scene.on_screen {
            // SAFETY: on the game's thread.
            if unsafe { player.cancel() } {
                log!("SKIPPED scene {} before it appeared", scene.number);
            }
            return;
        }
        let force = skip.kind.is_some_and(Kind::is_forced);
        // SAFETY: on the game's thread, and the scene is on the screen.
        if unsafe { player.skip(force) } {
            log!("SKIPPED scene {}", scene.number);
        } else if skip.is_over() {
            log!("the game does not let scene {} be skipped", scene.number);
        }
    }

    /// Stops the movie whose window was hidden.
    fn stop_movie(&mut self, now: u64) {
        let Some((stop, player)) = self.movie.as_mut().zip(self.players.movies.as_ref()) else {
            return;
        };
        let playing = player.is_playing();
        if stop.is_due(playing, now) {
            log!("STOPPED the movie of a hidden window");
            // SAFETY: on the game's thread.
            unsafe { player.stop() };
        } else if stop.is_over(playing, now) {
            self.movie = None;
        }
    }
}

impl Handler for Session {
    fn frame(&mut self) {
        scripts::apply();
        let now = self.now();
        if now >= self.looked + PAUSE {
            self.looked = now;
            self.skip_scene(now);
            self.stop_movie(now);
        }
    }

    fn refuses(&mut self, opening: &Opening<'_>) -> bool {
        let Some(hidden) = self.skips.hides(opening, &self.progress) else {
            return false;
        };
        if matches!(hidden, Hidden::Movie(_) | Hidden::Briefing) {
            // Without this the movie would play later, in the garage or in the mission.
            if self.players.movies.is_none() {
                return false;
            }
            self.movie = Some(Stop::new(self.now()));
        }
        if self.hidden.check(hidden) != Verdict::Skip {
            log!("HIDDEN {} {hidden:?}", opening.name);
        }
        true
    }

    fn changed(&mut self, event: &Event) {
        match event {
            Event::Opened { name, window, .. } => {
                let mission = mission();
                if matches!(&name[..], "02_MissionResult" | "01_Movie") {
                    log!("MISSION {mission:?} when {name} opened");
                }
                self.progress.see(mission);
                self.progress.opened(name);
                self.skips.opened(name, *window);
                if name.starts_with("01_Movie") {
                    // This one is to be seen.
                    self.movie = None;
                }
            }
            Event::Closed { .. } => {}
        }
        if let Some(record) = &mut self.record {
            record(event);
        }
    }
}
