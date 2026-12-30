//! What the pointer is over and what it holds down.

/// `T`: the parts of a window; its default is no part.
#[derive(Debug, Clone, Copy, Default)]
pub struct Touch<T> {
    pub over: T,
    held: T,
}

impl<T: Copy + Default + PartialEq> Touch<T> {
    /// The pointer is over `part` now; whether that is another one.
    pub fn to(&mut self, part: T) -> bool {
        part != std::mem::replace(&mut self.over, part)
    }

    /// It left the window; whether something has to be drawn.
    pub fn away(&mut self) -> bool {
        self.held = T::default();
        self.to(T::default())
    }

    pub fn hold(&mut self) {
        self.held = self.over;
    }

    /// The button is up over `part`: what was pressed, if it was that.
    pub fn let_go(&mut self, part: T) -> Option<T> {
        self.to(part);
        Some(std::mem::take(&mut self.held)).filter(|held| *held == part)
    }

    /// How a control looks: under the pointer, pressed.
    pub fn on(&self, part: T) -> (bool, bool) {
        let over = self.over == part;
        (over, over && self.held == part)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_was_pressed_and_let_go_counts() {
        let mut touch = Touch::<u8>::default();
        assert!(touch.to(1) && !touch.to(1));
        touch.hold();
        assert_eq!(touch.on(1), (true, true));
        assert_eq!(touch.let_go(2), None);
        touch.hold();
        assert_eq!(touch.let_go(2), Some(2));
        assert_eq!(touch.on(2), (true, false));
        assert!(touch.away() && !touch.away());
    }
}
