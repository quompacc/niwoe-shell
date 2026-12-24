//! The form the desktop's layout gives every surface: the floating layout
//! is round, the compact one square. One switch per process; the shared
//! drawing functions ask here, so a program is square as a whole without
//! knowing about it. What must stay round in both (switches, slider knobs,
//! radio marks, dots, avatars) is drawn as a capsule, which does not ask.

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};

static SQUARE: AtomicBool = AtomicBool::new(false);

thread_local! {
    static HERE: Cell<Option<bool>> = const { Cell::new(None) };
}

/// Square or round corners from now on, in the whole process.
pub fn set_square(square: bool) {
    SQUARE.store(square, Ordering::Relaxed);
}

pub fn square() -> bool {
    HERE.get().unwrap_or_else(|| SQUARE.load(Ordering::Relaxed))
}

/// Run `body` with this form on the current thread only: a picture made
/// ahead for another user's look, or a test beside others.
pub fn with_square<T>(square: bool, body: impl FnOnce() -> T) -> T {
    struct Back(Option<bool>);
    impl Drop for Back {
        fn drop(&mut self) {
            HERE.set(self.0);
        }
    }
    let _back = Back(HERE.replace(Some(square)));
    body()
}

/// A corner radius as the layout wants it: itself, or none.
pub fn radius(round: i32) -> i32 {
    if square() {
        0
    } else {
        round
    }
}

/// [`radius`] for fractional pixels.
pub fn radius_f(round: f32) -> f32 {
    if square() {
        0.0
    } else {
        round
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_layout_takes_every_corner_away_and_gives_it_back() {
        assert_eq!((radius(12), radius_f(6.5)), (12, 6.5));
        with_square(true, || {
            assert_eq!((radius(12), radius_f(6.5)), (0, 0.0));
            with_square(false, || assert_eq!(radius(12), 12));
            assert_eq!(radius(12), 0);
        });
        assert_eq!(radius(12), 12);
    }

    #[test]
    fn a_thread_of_its_own_is_not_touched() {
        with_square(true, || {
            assert!(!std::thread::spawn(square).join().unwrap());
        });
    }
}
