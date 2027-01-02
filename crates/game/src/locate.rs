//! Finds the game's functions and global objects.

use crate::module::GameModule;
use crate::process::Process;
use garageskips_core::memory::Memory;
use garageskips_core::pattern::{Pattern, relative_target};
use std::collections::BTreeMap;

/// A place in the game's code that can be told by its bytes, and what it leads to.
#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub pattern: &'static str,
    pub leads: &'static [Lead],
}

#[derive(Clone, Copy, Debug)]
pub struct Lead {
    pub name: &'static str,
    /// Where the pattern has the relative address, which ends its instruction, or `None` for the place itself.
    pub operand: Option<usize>,
    pub to: Section,
}

/// Where an address has to be. Anything else is no match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Code,
    Data,
}

/// The distinct addresses that each name was found to lead to.
#[derive(Clone, Debug, Default)]
pub struct Places(BTreeMap<&'static str, Vec<u64>>);

impl Places {
    /// Whether there is at least one address for each name.
    pub fn is_complete(&self) -> bool {
        self.0.values().all(|places| !places.is_empty())
    }

    /// The address for a name, or how many there are if it is not exactly one.
    pub fn only(&self, name: &str) -> Result<u64, usize> {
        match self.0.get(name).map(Vec::as_slice) {
            Some(&[one]) => Ok(one),
            other => Err(other.map_or(0, <[_]>::len)),
        }
    }
}

/// Searches the game's code for these sites.
pub fn scan(module: &GameModule, sites: &[Site]) -> Places {
    let leads = sites.iter().flat_map(|s| s.leads);
    let mut found = Places(leads.map(|lead| (lead.name, Vec::new())).collect());
    for range in &module.code {
        let code = GameModule::copy(range);
        for site in sites {
            let pattern = Pattern::parse(site.pattern).expect("the patterns are constants");
            let matches = pattern.find_all(&code);
            for (lead, at) in site
                .leads
                .iter()
                .flat_map(|lead| matches.iter().map(move |at| (lead, *at)))
            {
                let offset = match lead.operand {
                    None => Some(at as i64),
                    Some(operand) => relative_target(&code, at + operand, at + operand + 4),
                };
                let expected = |t: &u64| match lead.to {
                    Section::Code => module.is_code(*t),
                    Section::Data => module.contains(*t) && !module.is_code(*t),
                };
                let target = offset.and_then(|o| range.start.checked_add_signed(o));
                let places = found.0.entry(lead.name).or_default();
                if let Some(t) = target.filter(expected).filter(|t| !places.contains(t)) {
                    places.push(t);
                }
            }
        }
    }
    found
}

/// The object that a singleton of the game holds, if it exists already. The names are incomplete until the game has
/// set up its reflection data.
pub fn singleton(name: &str) -> Option<u64> {
    let slot = from_singleton::map().get(name)?.as_ptr() as u64;
    Process.ptr(slot)
}
