//! Redraws that follow the pointer, at most one per frame of the monitor.
//!
//! A fast mouse reports a thousand times a second. Every redraw takes a
//! buffer the size of the output, and niri gives none back before the
//! events that are already waiting are handled: drawing for each report
//! once filled the memory within seconds.

/// Whether a drawn frame is still on its way to the screen.
#[derive(Debug, Default)]
pub(crate) struct FramePace {
    waiting: bool,
    changed: bool,
}

impl FramePace {
    /// Something changed. True: draw now and ask for a frame callback;
    /// false: [`FramePace::shown`] will say to.
    pub(crate) fn wants_drawing(&mut self) -> bool {
        self.changed = self.waiting;
        !std::mem::replace(&mut self.waiting, true)
    }

    /// The frame callback came. True when something changed since.
    pub(crate) fn shown(&mut self) -> bool {
        self.waiting = false;
        std::mem::take(&mut self.changed)
    }

    /// The surface went, and the callback with it.
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thousand_reports_draw_once_per_frame() {
        let mut pace = FramePace::default();
        let drawn = (0..1000).filter(|_| pace.wants_drawing()).count();
        assert_eq!(drawn, 1);
        assert!(pace.shown(), "the last position is still to be drawn");
        assert!(pace.wants_drawing());
    }

    #[test]
    fn nothing_is_drawn_when_nothing_changed() {
        let mut pace = FramePace::default();
        assert!(pace.wants_drawing());
        assert!(!pace.shown());
        assert!(!pace.shown());
    }

    #[test]
    fn a_lost_callback_does_not_stop_the_drawing() {
        let mut pace = FramePace::default();
        assert!(pace.wants_drawing());
        pace.reset();
        assert!(pace.wants_drawing());
    }
}
