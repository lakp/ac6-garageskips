//! Finds the game's functions and global objects.

use crate::extent::bounds;
use crate::module::GameModule;
use garageskips_core::code::{self, Read};
use garageskips_core::pattern::{Pattern, relative_target};
use garageskips_core::texts;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug)]
enum Resolve {
    /// The match itself.
    Here,
    /// The address in the relative operand at the first offset, of an instruction ending at the second.
    Relative(usize, usize),
    /// The same for an address in the game's data.
    RelativeData(usize, usize),
}

struct Site {
    name: &'static str,
    pattern: &'static str,
    resolve: Resolve,
}

/// Gives the player a part at a fixed point in the story.
pub const GIVE_FIXED: &str = "GiveFixedPart";
/// Makes a step of a menu.
pub const CREATE_STEP: &str = "CreateMenuStep";
/// Runs a menu step that consists of an open window.
pub const RUN_WINDOW: &str = "RunWindow";

/// Where the pointer to the player for real-time scenes is, `CSRemo`.
pub const SCENE_PLAYER: &str = "ScenePlayer";
/// Asks that player to skip the scene, for the key that does it.
pub const SKIP_SCENE: &str = "SkipScene";

/// The one place that skips a scene and then closes the window with the key.
const SKIPS_SCENE: &str = "48 8D 54 24 50 48 8B 0D ?? ?? ?? ?? E8 ?? ?? ?? ?? 45 33 C0 41 8D 50 02 48 8D 4C 24 50 E8";

const SITES: [Site; 5] = [
    Site {
        name: SCENE_PLAYER,
        pattern: SKIPS_SCENE,
        resolve: Resolve::RelativeData(8, 12),
    },
    Site {
        name: SKIP_SCENE,
        pattern: SKIPS_SCENE,
        resolve: Resolve::Relative(13, 17),
    },
    Site {
        name: GIVE_FIXED,
        pattern: "40 55 56 57 48 83 EC 30 48 C7 44 24 20 FE FF FF FF 48 89 5C 24 50 0F B6 EA 48 8B F9 32 DB \
                  48 8B 05 ?? ?? ?? ?? 48 8B 70 40 48 85 F6 0F 84 ?? ?? ?? ?? 48 8D 44 24 60",
        resolve: Resolve::Here,
    },
    Site {
        name: CREATE_STEP,
        pattern: "48 83 C1 10 48 8D 54 24 60 E8 ?? ?? ?? ?? 4C 8B F0 48 8B 7B 50 48 3B 38",
        resolve: Resolve::Relative(10, 14),
    },
    Site {
        name: RUN_WINDOW,
        pattern: "4C 89 44 24 18 55 53 56 57 41 54 41 56 41 57 48 8B EC 48 83 EC 50 48 C7 45 D0 FE FF FF FF \
                  49 8B F0 4C 8B E2 48 8B F9 48 83 B9 30 01 00 00 00 0F 85 ?? ?? ?? ?? 48 83 B9 A8 00 00 00 00",
        resolve: Resolve::Here,
    },
];

/// Searches the game's code for every known site, and returns the distinct addresses that each leads to.
pub fn scan(module: &GameModule) -> BTreeMap<&'static str, Vec<u64>> {
    let mut found: BTreeMap<_, Vec<u64>> = SITES.iter().map(|s| (s.name, Vec::new())).collect();
    for range in &module.code {
        let code = GameModule::copy(range);
        for site in &SITES {
            let Some(pattern) = Pattern::parse(site.pattern) else {
                continue;
            };
            let targets = found.entry(site.name).or_default();
            for at in pattern.find_all(&code) {
                let offset = match site.resolve {
                    Resolve::Here => Some(at as i64),
                    Resolve::Relative(operand, end) | Resolve::RelativeData(operand, end) => {
                        relative_target(&code, at + operand, at + end)
                    }
                };
                let target = offset.and_then(|o| range.start.checked_add_signed(o));
                let expected = |t: u64| match site.resolve {
                    Resolve::RelativeData(..) => module.contains(t) && !module.is_code(t),
                    _ => module.is_code(t),
                };
                if let Some(t) = target.filter(|t| expected(*t) && !targets.contains(t)) {
                    targets.push(t);
                }
            }
        }
    }
    found
}

/// Starts of the functions that call one of `targets` directly.
pub fn callers(module: &GameModule, targets: &[u64]) -> BTreeSet<u64> {
    let calls = module.code.iter().flat_map(|range| {
        let code = GameModule::copy(range);
        let calls_target = |at: &usize| {
            let to = relative_target(&code, at + 1, at + 5).and_then(|o| range.start.checked_add_signed(o));
            to.is_some_and(|to| targets.contains(&to))
        };
        let places: Vec<_> = memchr::memchr_iter(0xE8, &code).filter(calls_target).collect();
        places.into_iter().map(|at| range.start + at as u64)
    });
    calls.filter_map(|at| Some(bounds(module, at)?.start)).collect()
}

/// For each of the `wanted` addresses in the game's data, the starts of the functions whose code refers to it.
pub fn users(module: &GameModule, wanted: &BTreeSet<u64>) -> BTreeMap<u64, BTreeSet<u64>> {
    let mut found: BTreeMap<u64, BTreeSet<u64>> = BTreeMap::new();
    let (Some(first), Some(last)) = (wanted.first(), wanted.last()) else {
        return found;
    };
    for range in &module.code {
        let code = GameModule::copy(range);
        for (at, operand) in code.windows(4).enumerate() {
            let end = range.start + at as u64 + 4;
            let offset = i32::from_le_bytes([operand[0], operand[1], operand[2], operand[3]]);
            let to = end.wrapping_add_signed(offset.into());
            if (first..=last).contains(&&to)
                && wanted.contains(&to)
                && let Some(function) = bounds(module, end - 4)
            {
                found.entry(to).or_default().insert(function.start);
            }
        }
    }
    found
}

/// Names of menu windows in the game's data, with every place that has them.
pub fn window_names(module: &GameModule) -> BTreeMap<String, Vec<u64>> {
    let mut found: BTreeMap<String, Vec<u64>> = BTreeMap::new();
    for range in &module.data {
        for (at, name) in texts::window_names(&GameModule::copy(range)) {
            found.entry(name).or_default().push(range.start + at as u64);
        }
    }
    found
}

/// The functions that read any of these fields, with the fields that each reads.
pub fn readers(module: &GameModule, wanted: &[Read]) -> BTreeMap<u64, BTreeSet<Read>> {
    let mut found: BTreeMap<u64, BTreeSet<Read>> = BTreeMap::new();
    for range in &module.code {
        for (at, field) in code::reads(&GameModule::copy(range), wanted) {
            if let Some(function) = bounds(module, range.start + at as u64) {
                found.entry(function.start).or_default().insert(field);
            }
        }
    }
    found
}

/// Places in the game's data that hold this address.
pub fn pointers(module: &GameModule, address: u64) -> Vec<u64> {
    let mut found = Vec::new();
    for range in &module.data {
        let data = GameModule::copy(range);
        let words = data.as_chunks::<8>().0.iter().enumerate();
        let hits = words.filter(|(_, word)| u64::from_le_bytes(**word) == address);
        found.extend(hits.map(|(i, _)| range.start + 8 * i as u64));
    }
    found
}

/// The object that a singleton of the game holds, if it exists already. The names are incomplete until the game has
/// set up its reflection data.
pub fn singleton(name: &str) -> Option<u64> {
    use garageskips_core::memory::Memory;
    let slot = from_singleton::map().get(name)?.as_ptr() as u64;
    crate::process::Process.ptr(slot)
}
