//! Applies the settings while the game runs.

use crate::log;
use crate::scripts;
use garageskips_core::config::Config;
use garageskips_core::memory::Memory;
use garageskips_core::movies::Stop;
use garageskips_core::progress::Progress;
use garageskips_core::scenes::{self, Kind, Scene, Skip};
use garageskips_core::skips::{Hidden, Opening, Skips};
use garageskips_core::watch::{Muter, Verdict};
use garageskips_game::locate;
use garageskips_game::movies;
use garageskips_game::process::Process;
use garageskips_game::scenes as real_time;
use garageskips_game::sound::Sound;
use garageskips_game::windows::{Event, Handler};
use std::time::Instant;

/// How often to look for scenes and movies, in milliseconds.
const PAUSE: u64 = 10;
/// How often to log that the same thing was hidden.
const LOGGED: u32 = 20;

/// Gets each window that opens or closes.
pub type Record = Box<dyn FnMut(&Event) + Send>;

/// What plays scenes, movies and sound in the game, as far as it was found and is needed.
pub struct Players {
    pub scenes: Option<real_time::Player>,
    pub movies: Option<movies::Player>,
    pub sound: Option<Sound>,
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
    /// The scene that is playing, as it was then, and what is still to be done about it.
    scene: Option<Scene>,
    skip: Skip,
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
            skip: Skip::new(None),
            movie: None,
            record,
        }
    }

    /// In milliseconds.
    fn now(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    /// Logs what became of the scenes, and skips the one that is playing if it is one to skip.
    fn follow_scenes(&mut self) {
        let Some(player) = &self.players.scenes else { return };
        let scene = player.scene();
        let before = std::mem::replace(&mut self.scene, scene);
        let same = before.filter(|before| scene.is_some_and(|scene| scene.number == before.number));
        if let Some(before) = before.filter(|_| same.is_none()) {
            log!("SCENE {} is over", before.number);
        }
        let Some(scene) = scene else { return };
        let number = scene.number;
        if same.is_none() {
            let mission = mission();
            self.progress.see(mission);
            let kind = scenes::kind(number, &self.progress);
            log!("SCENE {number} in mission {mission:?}: {kind:?}");
            self.skip = Skip::new(kind.filter(|kind| kind.is_wanted(&self.config)));
        }
        if scene.on_screen && same.is_none_or(|before| !before.on_screen) {
            log!("SCENE {number} is on the screen");
        }
        let Some(kind) = self.skip.next(&scene) else { return };
        // SAFETY: on the game's thread, and a scene of the story is on the screen by now. There may be a reason why the
        // player may not skip one of those.
        let skipped = match kind {
            Kind::Story => unsafe { player.ask() },
            Kind::Launch | Kind::Startup | Kind::Shared => unsafe { player.end() },
        };
        match (skipped, scene.on_screen) {
            (true, false) => log!("SKIPPED scene {number} before it appeared"),
            (true, true) => log!("SKIPPED scene {number}"),
            (false, _) => log!("the game does not let scene {number} be skipped"),
        }
        if let Some(sound) = self
            .players
            .sound
            .filter(|_| kind == Kind::Startup && skipped && !scene.on_screen)
        {
            // SAFETY: on the game's thread.
            let waited = unsafe { sound.start_early() };
            log!("SOUND turned on early, the game had held it back for {waited:?} s");
        }
    }

    /// Logs how long the sound would have been off.
    fn follow_sound(&self) {
        if let Some(took) = self.players.sound.and_then(|sound| sound.took()) {
            log!("SOUND turned on by the game {took} ms later");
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
            self.follow_scenes();
            self.follow_sound();
            self.stop_movie(now);
        }
    }

    fn refuses(&mut self, opening: &Opening<'_>) -> bool {
        let Some(hidden) = self.skips.hides(opening, &self.progress) else {
            return false;
        };
        if hidden.has_movie() {
            // Without this the movie would play later, in the garage or in the mission.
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
