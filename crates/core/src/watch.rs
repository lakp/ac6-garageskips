//! Keeps logs readable: mutes chatty values.

use std::collections::HashMap;
use std::hash::Hash;

#[derive(Debug)]
pub struct Muter<K> {
    limit: u32,
    seen: HashMap<K, u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Log,
    /// Log this one and say that it is the last.
    LogLast,
    Skip,
}

impl<K: Eq + Hash> Muter<K> {
    pub fn new(limit: u32) -> Self {
        Self {
            limit,
            seen: HashMap::new(),
        }
    }

    pub fn check(&mut self, key: K) -> Verdict {
        let n = self.seen.entry(key).or_default();
        *n = n.saturating_add(1);
        match (*n).cmp(&self.limit) {
            std::cmp::Ordering::Less => Verdict::Log,
            std::cmp::Ordering::Equal => Verdict::LogLast,
            std::cmp::Ordering::Greater => Verdict::Skip,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mutes_after_limit() {
        let mut m = Muter::new(2);
        assert_eq!(
            [m.check(1), m.check(1), m.check(1)],
            [Verdict::Log, Verdict::LogLast, Verdict::Skip]
        );
        assert_eq!(m.check(2), Verdict::Log);
    }
}
