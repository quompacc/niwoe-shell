//! The one move from the boot picture to the login (approved draft "NIWOE
//! Boot und Login"): it starts with the first frame that has the blurred
//! wallpaper ready, runs for `Login::transition_ms` on the frames the
//! compositor asks for (frame callbacks, no timer) and ends in a still
//! picture. It never runs again.

use std::time::{Duration, Instant};

use niwoe_tokens::Login;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transition {
    enabled: bool,
    start: Option<Instant>,
    duration: Duration,
}

/// Where the move stands in one frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moment {
    /// Eased progress of the wallpaper and the wordmark, 0 to 1.
    pub travel: f32,
    /// Eased fade of clock, card and footer, 0 to 1; it starts later.
    pub content: f32,
}

impl Moment {
    pub const END: Moment = Moment {
        travel: 1.0,
        content: 1.0,
    };
}

impl Transition {
    pub fn new(enabled: bool) -> Transition {
        Transition {
            enabled,
            start: None,
            duration: Duration::from_millis(Login::DEFAULT.transition_ms as u64),
        }
    }

    /// Whether the boot picture is shown first.
    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// The moment at `now`; the first call starts the clock.
    pub fn at(&mut self, now: Instant) -> Moment {
        if !self.enabled {
            return Moment::END;
        }
        let start = *self.start.get_or_insert(now);
        let t = now.saturating_duration_since(start).as_secs_f32() / self.duration.as_secs_f32();
        if t >= 1.0 {
            return Moment::END;
        }
        let login = Login::DEFAULT;
        let from = login.content_from;
        Moment {
            travel: login.easing.at(t),
            content: login.easing.at(((t - from) / (1.0 - from)).max(0.0)),
        }
    }

    /// Whether another frame is needed after one drawn at `now`.
    pub fn wants_frame(&self, now: Instant) -> bool {
        match self.start {
            Some(start) if self.enabled => now.saturating_duration_since(start) < self.duration,
            // Not started: the first frame of the move is still to come.
            None => self.enabled,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_move_runs_once_and_then_asks_for_no_frames() {
        let mut transition = Transition::new(true);
        let start = Instant::now();
        assert!(transition.wants_frame(start));
        assert_eq!(transition.at(start).travel, 0.0);
        let mut last = 0.0;
        for ms in (0..700).step_by(16) {
            let now = start + Duration::from_millis(ms);
            let moment = transition.at(now);
            assert!(moment.travel >= last && moment.travel <= 1.0);
            assert!(moment.content <= moment.travel + 1e-6);
            assert!(transition.wants_frame(now));
            last = moment.travel;
        }
        let end = start + Duration::from_millis(Login::DEFAULT.transition_ms as u64);
        assert_eq!(transition.at(end), Moment::END);
        assert!(!transition.wants_frame(end));
        // Much later (the minute tick), still the end, still no frames.
        let later = end + Duration::from_secs(60);
        assert_eq!(transition.at(later), Moment::END);
        assert!(!transition.wants_frame(later));
    }

    #[test]
    fn content_waits_for_the_wallpaper() {
        let mut transition = Transition::new(true);
        let start = Instant::now();
        transition.at(start);
        let early = transition.at(start + Duration::from_millis(100));
        assert!(early.travel > 0.0);
        assert_eq!(early.content, 0.0);
    }

    #[test]
    fn switched_off_it_is_the_end_at_once() {
        let mut transition = Transition::new(false);
        let now = Instant::now();
        assert!(!transition.enabled());
        assert!(!transition.wants_frame(now));
        assert_eq!(transition.at(now), Moment::END);
    }
}
