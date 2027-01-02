//! The DLL me3 loads.
#![cfg(windows)]

mod log;
mod recorder;

use garageskips_core::config::Config;
use garageskips_game::app;
use garageskips_game::module::{GameModule, game_version, own_directory};
use std::ffi::c_void;
use std::time::{Duration, Instant};
use windows_sys::Win32::System::SystemServices::DLL_PROCESS_ATTACH;

const INI: &str = "ac6-garageskips.ini";
/// Version of the game's executable that the mod is made for: App Ver. 90.
const TESTED: &str = "1.9.0.0";

#[unsafe(no_mangle)]
extern "system" fn DllMain(_module: *mut c_void, reason: u32, _reserved: *mut c_void) -> i32 {
    if reason == DLL_PROCESS_ATTACH {
        // Only start a thread here: the loader lock is held, so nothing else is safe.
        let _ = std::thread::Builder::new().name("ac6-garageskips".into()).spawn(start);
    }
    1
}

fn start() {
    let Some(dir) = own_directory() else { return };
    let text = std::fs::read(dir.join(INI));
    let (config, warnings) = match &text {
        Ok(bytes) => Config::parse(&String::from_utf8_lossy(bytes)),
        Err(e) => {
            let warning = format!("using default settings, could not read {INI}: {}", e.kind());
            (Config::default(), vec![warning])
        }
    };
    if config.write_log {
        log::open(&dir);
    }
    std::panic::set_hook(Box::new(|p| log!("PANIC: {p}")));
    log!(
        "ac6-garageskips {}, records only, hides nothing",
        env!("CARGO_PKG_VERSION")
    );
    for warning in warnings {
        log!("WARNING: {warning}");
    }
    log!("{config:?}");
    // There is nothing to do yet but to record.
    if config.write_log {
        run();
    }
}

fn run() {
    /// How long to wait for the game's window, and then until the game has set itself up.
    const WINDOW: Duration = Duration::from_secs(120);
    const DELAY: Duration = Duration::from_secs(5);
    let version = game_version();
    let version = version.as_deref().unwrap_or("unknown");
    log!("game executable version: {version}");
    if version != TESTED {
        log!("WARNING: this version of the game was not tested, only {TESTED}");
    }
    let Some(module) = GameModule::current() else {
        log!("ERROR: could not read the game's executable header");
        return;
    };
    let start = Instant::now();
    while !app::has_window() && start.elapsed() < WINDOW {
        std::thread::sleep(Duration::from_millis(250));
    }
    // ac6-roguelike waits this long too, before it changes the functions. Next to it, they have to be found now.
    let shared = app::has_library("ac6_roguelike.dll");
    if !shared {
        std::thread::sleep(DELAY);
    }
    recorder::run(&module, version == TESTED, shared);
}
