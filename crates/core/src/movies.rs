//! Stops the movie of a window that was hidden. The game starts it apart from the window, so it would play by itself.

/// How long to look for the movie, in milliseconds. It may still be loading.
const PATIENCE: u64 = 3_000;
/// How long to wait before stopping it again.
const AGAIN: u64 = 250;

/// Follows the movie of one hidden window.
#[derive(Debug)]
pub struct Stop {
    until: u64,
    next: u64,
    seen: bool,
}

impl Stop {
    /// Has to be made when the window is hidden.
    pub fn new(now: u64) -> Self {
        Self {
            until: now + PATIENCE,
            next: now,
            seen: false,
        }
    }

    /// Whether to stop the movie now. `playing` tells if there is one.
    pub fn is_due(&mut self, playing: bool, now: u64) -> bool {
        self.seen |= playing;
        let due = playing && now >= self.next;
        if due {
            self.next = now + AGAIN;
        }
        due
    }

    /// Whether the movie is gone, or none came. The next one is not to be stopped.
    pub fn is_over(&self, playing: bool, now: u64) -> bool {
        !playing && (self.seen || now >= self.until)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stops_a_movie_that_starts_late_until_it_is_gone() {
        let mut stop = Stop::new(1_000);
        assert!(!stop.is_due(false, 1_000) && !stop.is_over(false, 1_000));
        assert!(stop.is_due(true, 1_100));
        assert!(!stop.is_due(true, 1_200), "stopped a moment ago");
        assert!(stop.is_due(true, 1_350) && !stop.is_over(true, 1_350));
        assert!(!stop.is_due(false, 1_400) && stop.is_over(false, 1_400));
    }

    #[test]
    fn gives_up_if_none_comes() {
        let stop = Stop::new(1_000);
        assert!(!stop.is_over(false, 3_900) && stop.is_over(false, 4_000));
    }
}
