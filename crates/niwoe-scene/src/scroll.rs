//! What is taller than its room: where it is scrolled to, and the bar.

use niwoe_tokens::Scrolling;

use crate::kit::Rect;

const S: Scrolling = Scrolling::DEFAULT;

/// The way in pixels for `steps` of the wheel.
pub fn way(steps: f64) -> f32 {
    (steps * S.wheel) as f32
}

/// The handle in `lane` for contents of `height`, seen through `view`
/// pixels and scrolled to `at`; none when all of it shows.
pub fn handle(lane: Rect, view: f32, height: f32, at: f32) -> Option<Rect> {
    let most = height - view;
    if most <= 0.0 {
        return None;
    }
    let h = (lane.h * view / height).max(S.bar_min as f32);
    let y = lane.y + (lane.h - h) * (at / most).clamp(0.0, 1.0);
    let w = S.bar as f32;
    Some(Rect::new(lane.x + (lane.w - w) / 2.0, y, w, h))
}

/// Where something is scrolled to.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Scroll(pub f32);

impl Scroll {
    /// Go on by `way`, no further than contents of `height` need it;
    /// whether it moved.
    pub fn by(&mut self, way: f32, view: f32, height: f32) -> bool {
        let to = (self.0 + way).clamp(0.0, (height - view).max(0.0));
        to != std::mem::replace(&mut self.0, to)
    }

    /// As little as needed for what lies from `top` to `bottom` to show.
    pub fn show(&mut self, top: f32, bottom: f32, view: f32) {
        self.0 = self.0.max(bottom - view).min(top);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_stays_inside_and_shows_what_is_asked_for() {
        let mut s = Scroll::default();
        assert!(!s.by(-5.0, 100.0, 300.0));
        assert!(s.by(500.0, 100.0, 300.0) && s.0 == 200.0);
        assert!(s.by(0.0, 100.0, 50.0) && s.0 == 0.0);
        s.show(150.0, 180.0, 100.0);
        assert_eq!(s.0, 80.0);
        s.show(90.0, 120.0, 100.0);
        assert_eq!(s.0, 80.0);
        s.show(10.0, 40.0, 100.0);
        assert_eq!(s.0, 10.0);
    }

    #[test]
    fn the_handle_goes_from_end_to_end() {
        let lane = Rect::new(90.0, 10.0, 10.0, 100.0);
        assert!(handle(lane, 100.0, 100.0, 0.0).is_none());
        let top = handle(lane, 100.0, 200.0, 0.0).unwrap();
        let end = handle(lane, 100.0, 200.0, 100.0).unwrap();
        assert_eq!((top.y, top.h, end.bottom()), (10.0, 50.0, 110.0));
        let long = handle(lane, 100.0, 1e6, 0.0).unwrap();
        assert_eq!(long.h, S.bar_min as f32);
    }
}
