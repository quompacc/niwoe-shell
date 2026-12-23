//! The magnifier's numbers: how much, and which part of the frozen picture
//! fills the screen. The point under the pointer stays under it, so moving
//! the pointer from edge to edge shows everything once.

/// The sizes, in the order of plus and minus. It opens at the second.
const LEVELS: [f64; 7] = [1.5, 2.0, 2.5, 3.0, 4.0, 6.0, 8.0];
const FIRST: usize = 1;
/// How far an arrow key goes, in parts of what is visible.
const STEP: f64 = 0.2;
/// What a wheel notch sends; touchpads send less, more often.
const NOTCH: f64 = 15.0;

/// A part of a picture, in its pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Debug, Clone)]
pub struct Magnifier {
    level: usize,
    scrolled: f64,
    /// The screen it is on and the place there, 0 to 1 each way. `None`
    /// until the pointer or a key says where.
    at: Option<(usize, f64, f64)>,
}

impl Default for Magnifier {
    fn default() -> Self {
        Self {
            level: FIRST,
            scrolled: 0.0,
            at: None,
        }
    }
}

impl Magnifier {
    pub fn screen(&self) -> Option<usize> {
        self.at.map(|(screen, ..)| screen)
    }

    /// The pointer is at `x`, `y` on `screen`, `w` × `h` large.
    pub fn point(&mut self, screen: usize, (x, y): (f64, f64), (w, h): (i32, i32)) {
        let part = |v: f64, size: i32| (v / f64::from((size - 1).max(1))).clamp(0.0, 1.0);
        self.at = Some((screen, part(x, w), part(y, h)));
    }

    /// One size up or down.
    pub fn resize(&mut self, larger: bool) {
        self.level = if larger {
            (self.level + 1).min(LEVELS.len() - 1)
        } else {
            self.level.saturating_sub(1)
        };
    }

    /// The wheel turned; up is larger. True when the size changed.
    pub fn scroll(&mut self, value: f64) -> bool {
        self.scrolled += value;
        if self.scrolled.abs() < NOTCH {
            return false;
        }
        let before = self.level;
        self.resize(self.scrolled < 0.0);
        self.scrolled = 0.0;
        self.level != before
    }

    /// An arrow key; starts on `screen` in the middle.
    pub fn step(&mut self, screen: usize, dx: i32, dy: i32) {
        let (screen, x, y) = self.at.unwrap_or((screen, 0.5, 0.5));
        // From the visible part to the way it can travel.
        let by = STEP / (LEVELS[self.level] - 1.0);
        let to = |v: f64, d: i32| (v + f64::from(d) * by).clamp(0.0, 1.0);
        self.at = Some((screen, to(x, dx), to(y, dy)));
    }

    /// What `screen` shows of its picture, `w` × `h` pixels large: all of
    /// it where the magnifier is not.
    pub fn part(&self, screen: usize, w: u32, h: u32) -> Part {
        let (w, h) = (f64::from(w), f64::from(h));
        match self.at {
            Some((here, x, y)) if here == screen => {
                let zoom = LEVELS[self.level];
                let (pw, ph) = (w / zoom, h / zoom);
                Part {
                    x: (w - pw) * x,
                    y: (h - ph) * y,
                    w: pw,
                    h: ph,
                }
            }
            _ => Part {
                x: 0.0,
                y: 0.0,
                w,
                h,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_point_under_the_pointer_stays() {
        let mut m = Magnifier::default();
        assert_eq!(m.part(0, 1920, 1080).w, 1920.0);
        for _ in 0..LEVELS.len() {
            for x in [0.0, 333.0, 960.0, 1919.0] {
                m.point(0, (x, 540.0), (1920, 1080));
                let part = m.part(0, 3840, 2160);
                // The picture's pixel shown at the pointer.
                let shown = part.x + x / 1919.0 * part.w;
                assert!((shown - x / 1919.0 * 3840.0).abs() < 0.01);
                assert!(part.x >= 0.0 && part.x + part.w <= 3840.0 + 1e-6);
            }
            m.resize(true);
        }
        // Another screen shows itself whole.
        assert_eq!(m.part(1, 100, 100).w, 100.0);
    }

    #[test]
    fn wheel_and_keys_change_size_and_place() {
        let mut m = Magnifier::default();
        assert!(!m.scroll(-5.0) && !m.scroll(-5.0) && m.scroll(-5.0));
        assert_eq!(LEVELS[m.level], 2.5);
        assert!(m.scroll(15.0));
        for _ in 0..20 {
            m.resize(false);
        }
        assert_eq!(m.level, 0);
        assert!(!m.scroll(15.0));
        for _ in 0..20 {
            m.step(1, 1, -1);
        }
        assert_eq!(m.screen(), Some(1));
        let part = m.part(1, 300, 300);
        assert_eq!((part.x + part.w, part.y), (300.0, 0.0));
    }
}
