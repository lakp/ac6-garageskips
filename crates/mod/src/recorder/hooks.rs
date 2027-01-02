//! Logs the windows that open, the steps that menus are made of, and the commands of the state machines.

use super::code::{KEY_GUIDE, SCENE_PLAYERS, SharedSaver, class_saver};
use super::describe;
use super::files::object_saver;
use crate::log;
use garageskips_core::memory::Memory;
use garageskips_core::texts;
use garageskips_core::watch::{Muter, Verdict};
use garageskips_game::commands::Observer;
use garageskips_game::locate;
use garageskips_game::menu::Step;
use garageskips_game::module::GameModule;
use garageskips_game::process::Process;
use garageskips_game::windows::Event;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

/// Logs each kind of menu step a few times, and saves the code that creates and runs it.
pub fn steps(module: &GameModule, code: &SharedSaver) -> impl Fn(Step) + Send + Sync + use<> {
    const LOGGED: u32 = 12;
    let (game, code) = (module.clone(), Arc::clone(code));
    let (steps, new_steps) = std::sync::mpsc::channel::<Step>();
    // On another thread, because following the code takes too long for the game's own.
    std::thread::spawn(move || {
        let mut muter = Muter::new(LOGGED);
        for s in new_steps {
            let verdict = muter.check(s.creator);
            if verdict == Verdict::Skip {
                continue;
            }
            let held: Vec<_> = s.held.iter().map(|v| describe(&game, *v)).collect();
            log!(
                "STEP {} made by +{:#x} from [{}]{}",
                describe(&game, s.step),
                game.rva(s.creator),
                held.join(", "),
                last(verdict)
            );
            let mut code = code.lock().unwrap_or_else(PoisonError::into_inner);
            code.save(&game, s.creator, 3);
            // The function that runs a step is the third in its table.
            if let Some(run) = Process.ptr(s.step).and_then(|table| Process.ptr(table + 0x10)) {
                code.save(&game, run, 2);
            }
        }
    });
    move |step| drop(steps.send(step))
}

/// Logs windows. Those that the mod may have to hide are never muted, and what belongs to them is saved.
pub fn window_events(module: &GameModule, code: &SharedSaver) -> impl Fn(Event) + Send + Sync + use<> {
    const LOGGED: u32 = 10;
    /// Of each window, save what belongs to it this often.
    const SAVED: u32 = 8;
    let game = module.clone();
    let classes = Mutex::new(class_saver(module, code));
    let objects = Mutex::new(object_saver(module));
    let state = Mutex::new((Muter::new(LOGGED), Muter::new(SAVED), HashMap::new()));
    move |event| {
        let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
        let (shown, saved, names) = &mut *state;
        match event {
            Event::Opened {
                name,
                step,
                window,
                parent,
            } => {
                let wanted = texts::is_wanted(&name);
                let verdict = if wanted {
                    Verdict::Log
                } else {
                    shown.check(name.clone())
                };
                if verdict == Verdict::Skip {
                    return;
                }
                log!(
                    "WINDOW {name} opened by step {step:x}: {}, parent {}{}",
                    describe(&game, window),
                    describe(&game, parent),
                    last(verdict)
                );
                let classes = classes.lock().unwrap_or_else(PoisonError::into_inner);
                for table in [step, window, parent].into_iter().filter_map(|o| Process.ptr(o)) {
                    let _ = classes.send(table);
                }
                if wanted && saved.check(name.clone()) != Verdict::Skip {
                    let objects = objects.lock().unwrap_or_else(PoisonError::into_inner);
                    for (what, object) in [("step", step), ("window", window), ("parent", parent)] {
                        let _ = objects.send((format!("{name} {what} {object:x}"), object));
                    }
                    if name == KEY_GUIDE {
                        for (player, object) in locate::singletons(&SCENE_PLAYERS) {
                            log!(
                                "SCENES {player}: {}",
                                object.map_or("none".into(), |o| describe(&game, o))
                            );
                            let Some(object) = object else { continue };
                            let _ = objects.send((format!("{player} {object:x}"), object));
                            if let Some(table) = Process.ptr(object) {
                                let _ = classes.send(table);
                            }
                        }
                    }
                }
                names.insert(step, name);
            }
            Event::Closed { step, status } => {
                if let Some(name) = names.remove(&step) {
                    log!("WINDOW {name} closed by step {step:x}, status {status:#x}");
                }
            }
        }
    }
}

/// Logs the commands of the state machines. Of most, the first few are enough.
pub fn command_log() -> Observer {
    /// Plays a voice line.
    const TALK: i32 = 1;
    /// Opens a tutorial or an unlock message.
    const POPUP: i32 = 226;
    let muters = Mutex::new((Muter::new(10), Muter::new(300)));
    Box::new(move |number, values| {
        let verdict = {
            let mut muters = muters.lock().unwrap_or_else(PoisonError::into_inner);
            match number {
                POPUP => Verdict::Log,
                TALK => muters.1.check(number),
                _ => muters.0.check(number),
            }
        };
        if verdict == Verdict::Skip {
            return;
        }
        let text = |v: Option<i32>| v.map_or("?".into(), |v| v.to_string());
        let values: Vec<_> = values().into_iter().map(text).collect();
        log!("COMMAND {number} [{}]{}", values.join(", "), last(verdict));
    })
}

fn last(verdict: Verdict) -> &'static str {
    match verdict {
        Verdict::LogLast => " (muted from now on)",
        _ => "",
    }
}
