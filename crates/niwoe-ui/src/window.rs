//! The buttons at the upper right of every window: which ones there are,
//! where they lie and what they show. The programs, the settings and the
//! compositor all take them from here, so no window differs.

use niwoe_tokens::WindowBar;

use crate::effect::Symbol;

const BAR: WindowBar = WindowBar::DEFAULT;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Button {
    Minimize,
    /// Fill the screen, or go back to the size before.
    Fill,
    Close,
}

impl Button {
    /// From the left.
    pub const ALL: [Button; 3] = [Button::Minimize, Button::Fill, Button::Close];

    pub fn symbol(self, filled: bool) -> Symbol {
        match self {
            Button::Minimize => Symbol::Minus,
            // Two windows on each other: back to its place among the others.
            Button::Fill if filled => Symbol::Copy,
            Button::Fill => Symbol::Maximize,
            Button::Close => Symbol::Close,
        }
    }
}

/// What a window has now. The compositor says what it can do: a button that
/// does nothing is not shown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Buttons {
    pub minimize: bool,
    pub fill: bool,
    /// The window fills the screen beside the bar.
    pub filled: bool,
    /// It has the whole screen: there is nothing left to fill.
    pub whole: bool,
}

impl Buttons {
    pub fn has(self, button: Button) -> bool {
        match button {
            Button::Minimize => self.minimize,
            Button::Fill => self.fill && !self.whole,
            Button::Close => true,
        }
    }

    /// Those shown, each with its left edge in a window `width` wide.
    pub fn places(self, width: i32) -> impl Iterator<Item = (Button, i32)> {
        let start = self.start(width);
        let shown = Button::ALL.into_iter().filter(move |b| self.has(*b));
        shown.zip((start..).step_by(BAR.button as usize))
    }

    /// Where the first one begins.
    pub fn start(self, width: i32) -> i32 {
        let count = Button::ALL.iter().filter(|b| self.has(**b)).count();
        width - BAR.end - count as i32 * BAR.button
    }

    /// The window can be pulled at its edges.
    pub fn free(self) -> bool {
        !self.filled && !self.whole
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_stays_at_its_place_and_nothing_shows_that_does_nothing() {
        let end = 800 - BAR.end - BAR.button;
        let all = Buttons {
            minimize: true,
            fill: true,
            ..Buttons::default()
        };
        for buttons in [Buttons::default(), all, Buttons { whole: true, ..all }] {
            let places: Vec<_> = buttons.places(800).collect();
            assert_eq!(places.last(), Some(&(Button::Close, end)));
            assert_eq!(places[0].1, buttons.start(800));
        }
        assert_eq!(Buttons::default().places(800).count(), 1);
        assert_eq!(all.places(800).count(), 3);
        assert_eq!(Buttons { whole: true, ..all }.places(800).count(), 2);
    }
}
