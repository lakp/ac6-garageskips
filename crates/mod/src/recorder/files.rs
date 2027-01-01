//! Saves state machines and what belongs to menus, each to a file of its own.

use super::code::hex;
use crate::log;
use garageskips_core::esd;
use garageskips_core::memory::Memory;
use garageskips_game::module::GameModule;
use garageskips_game::objects;
use garageskips_game::process::Process;
use std::collections::BTreeSet;
use std::fs::File;
use std::io::Write;
use std::sync::mpsc::Sender;
use std::time::Duration;

/// Saves state machines, each once per session: name, address and contents, one line for each.
#[derive(Debug, Default)]
pub struct MachineSaver {
    file: Option<File>,
    saved: BTreeSet<String>,
}

impl MachineSaver {
    pub fn run(&mut self, repository: u64) {
        let found = esd::machines(&Process, repository);
        let new: Vec<_> = found.iter().filter(|m| !self.saved.contains(&m.name)).collect();
        if new.is_empty() {
            return;
        }
        if self.file.is_none() {
            self.file = log::create("machines.txt").ok();
        }
        let Some(file) = &mut self.file else { return };
        let mut names = Vec::new();
        for machine in new {
            let Some(bytes) = Process.bytes(machine.address, machine.size) else {
                continue;
            };
            if writeln!(file, "{} {:x} {}", machine.name, machine.address, hex(&bytes)).is_ok() {
                self.saved.insert(machine.name.clone());
                names.push(&machine.name[..]);
            }
        }
        if !names.is_empty() {
            log!("state machines: {} found, new: [{}]", found.len(), names.join(" "));
        }
    }
}

/// Describes the objects behind the windows it is sent, a moment after they opened.
pub fn object_saver(module: &GameModule) -> Sender<(String, u64)> {
    const MOST: usize = 80;
    const OBJECTS: usize = 300;
    /// Time for the window to be filled.
    const FILLED: Duration = Duration::from_millis(150);
    let game = module.clone();
    let (objects, new_objects) = std::sync::mpsc::channel::<(String, u64)>();
    std::thread::spawn(move || {
        let Ok(mut file) = log::create("objects.txt") else {
            return;
        };
        for (number, (name, object)) in new_objects.iter().take(MOST).enumerate() {
            std::thread::sleep(FILLED);
            let lines = objects::graph(&game, object, OBJECTS);
            let _ = writeln!(file, "== {number} {name}\n{}", lines.join("\n"));
            log!("objects {number}, {name}: {} saved", lines.len());
        }
    });
    objects
}
