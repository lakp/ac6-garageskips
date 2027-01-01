//! Which menu windows are open, judging only by which ones run.

#[derive(Debug, Default)]
pub struct Windows {
    /// Counts frames. Each window runs once per frame, so a new one starts when one runs again.
    frame: u64,
    /// The step of each open window, and the frame it last ran in.
    open: Vec<(u64, u64)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Opened,
    Closed,
}

impl Windows {
    pub const fn new() -> Self {
        Self {
            frame: 0,
            open: Vec::new(),
        }
    }

    /// Has to be called each time a window has run. Returns what is new about it.
    pub fn ran(&mut self, step: u64, still_open: bool) -> Option<Change> {
        let place = self.open.iter().position(|w| w.0 == step);
        match (place, still_open) {
            (None, false) => None,
            (None, true) => {
                self.open.push((step, self.frame));
                Some(Change::Opened)
            }
            (Some(i), false) => {
                self.open.remove(i);
                Some(Change::Closed)
            }
            (Some(i), true) => {
                if self.open[i].1 == self.frame {
                    // Forget those that did not run in the frame that ends here.
                    let ended = self.frame;
                    self.frame += 1;
                    self.open[i].1 = self.frame;
                    self.open.retain(|w| w.1 >= ended);
                } else {
                    self.open[i].1 = self.frame;
                }
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_windows_once() {
        let mut w = Windows::new();
        assert_eq!(w.ran(1, false), None, "it never opened");
        assert_eq!(w.ran(1, true), Some(Change::Opened));
        assert_eq!(w.ran(2, true), Some(Change::Opened));
        for _ in 0..3 {
            assert_eq!((w.ran(1, true), w.ran(2, true)), (None, None));
        }
        assert_eq!(w.ran(2, false), Some(Change::Closed));
        assert_eq!(w.ran(2, true), Some(Change::Opened), "opened again");
    }

    #[test]
    fn forgets_windows_that_stop_running() {
        let mut w = Windows::new();
        w.ran(1, true);
        w.ran(2, true);
        for _ in 0..3 {
            w.ran(1, true);
        }
        assert_eq!(w.ran(2, true), Some(Change::Opened));
    }
}
