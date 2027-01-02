//! Checks what the mod would change in scripts that it recorded: each file is an `ac6-garageskips.machines.txt`.

use garageskips_core::config::Config;
use garageskips_core::esd::{Contents, Machine};
use garageskips_core::memory::Memory;
use garageskips_core::scripts::Script;
use std::collections::BTreeSet;
use std::process::ExitCode;

/// A recorded script, at the address it had in the game.
struct Recorded {
    address: u64,
    bytes: Vec<u8>,
}

impl Recorded {
    fn place(&self, address: u64, length: usize) -> Option<std::ops::Range<usize>> {
        let start = usize::try_from(address.checked_sub(self.address)?).ok()?;
        let end = start.checked_add(length)?;
        (end <= self.bytes.len()).then_some(start..end)
    }
}

impl Memory for Recorded {
    fn read(&self, address: u64, buf: &mut [u8]) -> bool {
        let Some(place) = self.place(address, buf.len()) else {
            return false;
        };
        buf.copy_from_slice(&self.bytes[place]);
        true
    }
}

/// Name, address and contents, as the recorder writes them.
fn parse(line: &str) -> Option<(Machine, Recorded)> {
    let mut words = line.split_whitespace();
    let (name, address, hex) = (words.next()?, words.next()?, words.next()?);
    let address = u64::from_str_radix(address, 16).ok()?;
    let digit = |d: &u8| (*d as char).to_digit(16);
    let bytes = hex.as_bytes().chunks(2).map(|pair| {
        let [high, low] = pair else { return None };
        Some((digit(high)? * 16 + digit(low)?) as u8)
    });
    let bytes: Vec<_> = bytes.collect::<Option<_>>()?;
    let machine = Machine {
        name: name.into(),
        address,
        size: bytes.len(),
    };
    Some((machine, Recorded { address, bytes }))
}

/// Makes the changes, and returns how many there were for each purpose. Fails if any cannot be told or made, or if
/// there are more to make after that.
fn check(script: Script, machine: &Machine, recorded: &mut Recorded) -> Result<Vec<(String, usize)>, String> {
    let findings = |recorded: &Recorded| {
        let contents = Contents::read(recorded, machine).ok_or("cannot be read")?;
        let all = script
            .findings(&machine.name, &contents, &Config::default())
            .into_iter();
        all.map(|(what, found)| Ok((what, found?)))
            .collect::<Result<Vec<_>, String>>()
    };
    let first = findings(recorded)?;
    for change in first.iter().flat_map(|(_, changes)| changes) {
        let place = recorded.place(change.place, 8).ok_or("a change is outside of it")?;
        if recorded.u64(change.place) != Some(change.now) {
            return Err("a change does not fit".into());
        }
        recorded.bytes[place].copy_from_slice(&change.to.to_le_bytes());
    }
    if findings(recorded)?.iter().any(|(_, changes)| !changes.is_empty()) {
        return Err("is not done after its changes".into());
    }
    Ok(first.into_iter().map(|(what, changes)| (what, changes.len())).collect())
}

fn main() -> ExitCode {
    let (mut names, mut failed) = (BTreeSet::new(), false);
    for path in std::env::args().skip(1) {
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) => {
                println!("FAILED {path}: {e}");
                failed = true;
                continue;
            }
        };
        for line in text.lines().filter(|line| !line.is_empty()) {
            let Some((machine, mut recorded)) = parse(line) else {
                println!("FAILED {path}: a line makes no sense");
                failed = true;
                continue;
            };
            let Some(script) = Script::named(&machine.name) else {
                continue;
            };
            match check(script, &machine, &mut recorded) {
                Ok(done) => {
                    for (what, count) in done.into_iter().filter(|(_, count)| *count > 0) {
                        println!("{path}: {what}: {count} changes");
                    }
                }
                Err(e) => {
                    println!("FAILED {path}: {}: {e}", machine.name);
                    failed = true;
                }
            }
            names.insert(machine.name);
        }
    }
    println!("{} scripts checked", names.len());
    if failed || names.is_empty() {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
