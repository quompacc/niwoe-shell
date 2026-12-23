//! Larger text: everything a surface shows grows together, text, symbols
//! and click targets, so nothing is cut off and nothing has to be laid out
//! twice.
//!
//! A program keeps laying out in its own logical pixels. At 125 % one of
//! them is 1.25 of the compositor's, and the surface is drawn at its
//! monitor's scale times 1.25 ([`Scale::enlarged`]), sharp, never enlarged
//! from a smaller picture. [`Zoom`] turns sizes and places from one kind of
//! pixel into the other, at the edge to the compositor only.

use crate::Scale;

/// How large a program shows itself, in percent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Zoom(u32);

/// How a buffer goes onto its surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shown {
    /// The surface's size in the compositor's logical pixels.
    pub size: (u32, u32),
    /// The part of the buffer to show, when not all of it: rounding can
    /// make the buffer a pixel larger than the surface.
    pub part: Option<(u32, u32)>,
}

impl Zoom {
    pub const NONE: Self = Self(100);

    /// `percent`, or the largest of `offered` below it at which every one
    /// of `outputs` (logical sizes) still has `room`.
    pub fn fitting(
        percent: u32,
        offered: &[u32],
        room: (u32, u32),
        outputs: impl Iterator<Item = (u32, u32)> + Clone,
    ) -> Self {
        let fits = |zoom: &Self| {
            outputs
                .clone()
                .all(|(w, h)| zoom.inward(w) >= room.0 && zoom.inward(h) >= room.1)
        };
        offered
            .iter()
            .filter(|size| **size > 100 && **size <= percent)
            .map(|size| Self(*size))
            .filter(fits)
            .max_by_key(|zoom| zoom.0)
            .unwrap_or(Self::NONE)
    }

    pub fn percent(self) -> u32 {
        self.0
    }

    /// The program's pixels as the compositor's, rounded down: what comes
    /// back through [`Self::inward`] is the same number again.
    pub fn outward(self, v: i32) -> i32 {
        (i64::from(v) * i64::from(self.0)).div_euclid(100) as i32
    }

    /// The compositor's pixels as the program's, rounded up so that a
    /// surface always covers its output.
    pub fn inward(self, v: u32) -> u32 {
        (u64::from(v) * 100).div_ceil(u64::from(self.0)) as u32
    }

    /// The span from `start`, `extent` long, so that neighbours meet.
    pub fn span(self, start: i32, extent: i32) -> (i32, i32) {
        let from = self.outward(start);
        (from, self.outward(start + extent) - from)
    }

    /// A pointer position in the program's pixels.
    pub fn point(self, (x, y): (f64, f64)) -> (f64, f64) {
        let factor = f64::from(self.0) / 100.0;
        (x / factor, y / factor)
    }

    /// The scale to draw at on an output with `scale`.
    pub fn drawing(self, scale: Scale) -> Scale {
        scale.enlarged(self.0)
    }

    /// How a buffer drawn for `width` × `height` of the program's pixels is
    /// shown on an output with `scale`.
    pub fn shown(self, scale: Scale, width: u32, height: u32) -> Shown {
        let out = |v: u32| self.outward(v as i32) as u32;
        self.shown_in(scale, (out(width), out(height)), width, height)
    }

    /// Like [`Self::shown`], on a surface that must have exactly `size`:
    /// a session lock is ended by the compositor for one pixel more, and
    /// the way in and back out can add one.
    pub fn shown_in(self, scale: Scale, size: (u32, u32), width: u32, height: u32) -> Shown {
        let drawing = self.drawing(scale);
        let part = (self != Self::NONE).then(|| {
            (
                scale.len(size.0).min(drawing.len(width)),
                scale.len(size.1).min(drawing.len(height)),
            )
        });
        Shown { size, part }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OFFERED: [u32; 3] = [100, 125, 150];

    #[test]
    fn sizes_survive_the_way_out_and_back() {
        for zoom in OFFERED.map(Zoom) {
            for v in 0..3000 {
                assert_eq!(zoom.inward(zoom.outward(v) as u32), v as u32, "{zoom:?}");
            }
            // A full-screen surface covers its output.
            for width in [1280, 1366, 1707, 1920, 2560, 3840] {
                assert!(zoom.outward(zoom.inward(width) as i32) >= width as i32);
            }
        }
        assert_eq!(Zoom::NONE.outward(-7), -7);
    }

    #[test]
    fn a_lock_has_exactly_the_size_it_was_given() {
        // 3440 comes back as 3441 at 150 %: that locked people out.
        assert_eq!(Zoom(150).outward(Zoom(150).inward(3440) as i32), 3441);
        for steps in [120, 150, 180, 240] {
            let scale = Scale::from_steps(steps);
            for zoom in OFFERED.map(Zoom) {
                for given in 600..4000 {
                    let inner = zoom.inward(given);
                    let shown = zoom.shown_in(scale, (given, given), inner, inner);
                    assert_eq!(shown.size, (given, given));
                    // The part lies inside the buffer and fills the surface.
                    let part = shown.part.map_or(scale.len(given), |part| part.0);
                    assert!(part <= zoom.drawing(scale).len(inner));
                    assert!(
                        part.abs_diff(scale.len(given)) <= 1,
                        "{steps} {zoom:?} {given}"
                    );
                }
            }
        }
    }

    #[test]
    fn small_screens_limit_the_size() {
        let on = |percent, outputs: &[(u32, u32)]| {
            Zoom::fitting(percent, &OFFERED, (1040, 700), outputs.iter().copied()).percent()
        };
        assert_eq!(on(150, &[(1920, 1080)]), 150);
        assert_eq!(on(150, &[(1366, 768)]), 100);
        assert_eq!(on(150, &[(1600, 900)]), 125);
        assert_eq!(on(125, &[(3840, 2160)]), 125);
        // The smallest monitor counts; without any, the wish does.
        assert_eq!(on(150, &[(2560, 1440), (1280, 800)]), 100);
        assert_eq!(on(150, &[]), 150);
    }

    #[test]
    fn spans_meet() {
        for x in 0..50 {
            let (a, w) = Zoom(125).span(x, 7);
            assert_eq!(a + w, Zoom(125).span(x + 7, 3).0);
        }
    }

    #[test]
    fn a_full_screen_is_shown_pixel_for_pixel() {
        for steps in [120, 150, 180, 240] {
            let scale = Scale::from_steps(steps);
            for zoom in OFFERED.map(Zoom) {
                for width in [1280_u32, 1366, 1920, 2560] {
                    let shown = zoom.shown(scale, zoom.inward(width), 100);
                    let part = shown.part.map_or(scale.len(width), |part| part.0);
                    // As many buffer pixels as the compositor will show.
                    assert_eq!(part, scale.len(shown.size.0), "{steps} {zoom:?} {width}");
                }
            }
        }
    }
}
