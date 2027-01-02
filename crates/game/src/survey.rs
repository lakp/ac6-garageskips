//! Finds out how the game's code hangs together: who calls a function, and who uses a text.

use crate::extent::bounds;
use crate::module::GameModule;
use garageskips_core::pattern::relative_target;
use garageskips_core::texts;
use std::collections::{BTreeMap, BTreeSet};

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
