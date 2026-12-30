//! The way through a window's pages: back, and forward again. The store
//! and the settings share it.

/// Places one can go back to.
pub(crate) const PAST: usize = 50;

#[derive(Debug)]
pub(crate) struct Way<P> {
    past: Vec<P>,
    future: Vec<P>,
}

impl<P> Default for Way<P> {
    fn default() -> Self {
        Self {
            past: Vec::new(),
            future: Vec::new(),
        }
    }
}

impl<P> Way<P> {
    /// Something else is shown now; "back" leads to `before`.
    pub(crate) fn left(&mut self, before: P) {
        self.future.clear();
        self.past.push(before);
        if self.past.len() > PAST {
            self.past.remove(0);
        }
    }

    /// The window is new: nothing was shown before.
    pub(crate) fn begin(&mut self) {
        self.past.clear();
        self.future.clear();
    }

    /// Whether there is a place in that direction.
    pub(crate) fn can_step(&self, forward: bool) -> bool {
        match forward {
            true => !self.future.is_empty(),
            false => !self.past.is_empty(),
        }
    }

    /// From `now` to the place before it, or forward again.
    pub(crate) fn step(&mut self, forward: bool, now: P) -> Option<P> {
        let (from, to) = match forward {
            true => (&mut self.future, &mut self.past),
            false => (&mut self.past, &mut self.future),
        };
        let next = from.pop()?;
        to.push(now);
        Some(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn back_and_forward_meet_the_same_places() {
        let mut way = Way::default();
        assert_eq!(way.step(false, 0), None);
        way.left(1);
        way.left(2);
        assert_eq!(way.step(false, 3), Some(2));
        assert_eq!(way.step(false, 2), Some(1));
        assert!(!way.can_step(false));
        assert_eq!(way.step(true, 1), Some(2));
        way.left(2);
        assert!(!way.can_step(true), "another way was taken");
        (0..2 * PAST).for_each(|i| way.left(i));
        assert_eq!(way.past.len(), PAST);
        way.begin();
        assert!(!way.can_step(false));
    }
}
