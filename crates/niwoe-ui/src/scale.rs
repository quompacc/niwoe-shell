//! The output scale while drawing.
//!
//! Layout, input and every coordinate handed to the drawing functions stay
//! logical. The canvas behind them has physical pixels: `Scale::len` of the
//! logical size. A draw enters the scale of its surface once
//! ([`enter`]); the primitives in `effect` read it and rasterize text,
//! symbols, radii and shadows at that size, so nothing is enlarged from a
//! smaller picture. At scale 1 every conversion is the identity and the
//! pixels are the ones a scale-unaware draw would give.
//!
//! The scale belongs to the thread that draws. A worker that prepares
//! pictures for a surface enters its scale too.

use std::cell::Cell;

use tiny_skia::Transform;

use crate::paint::Rect;

/// An output scale. `wp_fractional_scale_v1` sends 1/120 steps; four times
/// finer ones also hold it enlarged to 125 % and 150 % ([`Scale::enlarged`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Scale(u32);

/// Steps per whole scale.
const STEPS: u32 = 480;
/// Of these in one step of the protocol.
const PER_PROTOCOL_STEP: u32 = 4;
/// Larger scales than this are a broken compositor, not a screen.
const MAX_STEPS: u32 = 10 * STEPS;

impl Default for Scale {
    fn default() -> Self {
        Self::ONE
    }
}

impl Scale {
    pub const ONE: Self = Self(STEPS);

    /// From the protocol's value (120 = 100 %).
    pub fn from_steps(steps: u32) -> Self {
        let steps = steps.saturating_mul(PER_PROTOCOL_STEP);
        Self(steps.clamp(STEPS / 2, MAX_STEPS))
    }

    /// The scale for a surface whose content is `percent` of its size.
    pub fn enlarged(self, percent: u32) -> Self {
        Self((self.0 * percent / 100).clamp(STEPS / 2, MAX_STEPS))
    }

    /// From a whole `wl_surface` buffer scale.
    pub fn whole(factor: i32) -> Self {
        Self(factor.clamp(1, 10) as u32 * STEPS)
    }

    pub fn factor(self) -> f32 {
        self.0 as f32 / STEPS as f32
    }

    /// A logical position as a physical one, to the nearest pixel.
    pub fn px(self, v: i32) -> i32 {
        let scaled = i64::from(v) * i64::from(self.0) + i64::from(STEPS / 2);
        scaled.div_euclid(i64::from(STEPS)) as i32
    }

    /// A logical extent in physical pixels, rounded half up as the protocol
    /// asks for buffer sizes. Never 0 for something that has an extent.
    pub fn len(self, v: u32) -> u32 {
        let scaled = (u64::from(v) * u64::from(self.0) + u64::from(STEPS / 2)) / u64::from(STEPS);
        (scaled as u32).max(u32::from(v > 0))
    }

    /// A physical extent in whole logical pixels, rounded up.
    pub fn logical_ceil(self, v: i32) -> i32 {
        (i64::from(v) * i64::from(STEPS)).div_euclid(i64::from(self.0)) as i32
            + i32::from((i64::from(v) * i64::from(STEPS)).rem_euclid(i64::from(self.0)) != 0)
    }

    /// A physical extent in whole logical pixels, to the nearest one.
    pub fn logical_round(self, v: i32) -> i32 {
        let half = i64::from(self.0 / 2);
        (i64::from(v) * i64::from(STEPS) + half).div_euclid(i64::from(self.0)) as i32
    }
}

thread_local! {
    static CURRENT: Cell<Scale> = const { Cell::new(Scale::ONE) };
}

/// Draws on this thread use `scale` until the guard is dropped.
#[must_use = "the scale ends with the guard"]
pub fn enter(scale: Scale) -> Entered {
    Entered(CURRENT.replace(scale))
}

/// What this thread measures and draws with from now on, outside of
/// [`enter`]. A program with one window measures its text where a key or the
/// mouse asks for it, and has to find the widths it is drawn with.
pub fn stay(scale: Scale) {
    CURRENT.set(scale);
}

/// Restores the scale that was current before [`enter`].
pub struct Entered(Scale);

impl Drop for Entered {
    fn drop(&mut self) {
        CURRENT.set(self.0);
    }
}

/// The scale of the current draw.
pub fn current() -> Scale {
    CURRENT.get()
}

/// [`Scale::px`] at the current scale.
pub fn px(v: i32) -> i32 {
    current().px(v)
}

/// [`Scale::len`] at the current scale.
pub fn len(v: u32) -> u32 {
    current().len(v)
}

/// Bytes of a 4-byte-per-pixel canvas for a logical `width`×`height`.
pub fn canvas_bytes(width: u32, height: u32) -> usize {
    len(width) as usize * len(height) as usize * 4
}

/// A tiny-skia canvas over `bytes` for a logical `width`×`height`.
pub fn canvas(bytes: &mut [u8], width: u32, height: u32) -> Option<tiny_skia::PixmapMut<'_>> {
    tiny_skia::PixmapMut::from_bytes(bytes, len(width), len(height))
}

/// The logical size of a canvas with `width`×`height` physical pixels.
pub fn logical_size(width: u32, height: u32) -> (u32, u32) {
    let scale = current();
    let logical = |v: u32| scale.logical_round(v as i32).max(0) as u32;
    (logical(width), logical(height))
}

/// Takes logical path coordinates to the canvas.
pub fn transform() -> Transform {
    let scale = current();
    if scale == Scale::ONE {
        return Transform::identity();
    }
    Transform::from_scale(scale.factor(), scale.factor())
}

/// Lines and marks up to this logical thickness keep one thickness wherever
/// they lie; larger shapes meet their neighbours exactly instead.
const HAIRLINE: i32 = 3;

/// `(start, extent)` in physical pixels of a logical span.
fn span(start: i32, extent: i32) -> (i32, i32) {
    let from = px(start);
    if extent <= HAIRLINE {
        return (from, len(extent.max(0) as u32) as i32);
    }
    (from, px(start + extent) - from)
}

/// `area` on the canvas, its edges on whole pixels.
pub fn rect(area: Rect) -> Rect {
    let (x, width) = span(area.x, area.width);
    let (y, height) = span(area.y, area.height);
    Rect {
        x,
        y,
        width,
        height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_is_the_identity() {
        for v in -50..200 {
            assert_eq!(Scale::ONE.px(v), v);
            assert_eq!(Scale::ONE.logical_ceil(v), v);
            assert_eq!(Scale::ONE.logical_round(v), v);
        }
        assert_eq!(Scale::ONE.len(1920), 1920);
        assert!(transform().is_identity());
    }

    #[test]
    fn buffer_sizes_round_half_up_like_the_protocol() {
        // 1.25: 3072 logical pixels fill a 3840 output.
        assert_eq!(Scale::from_steps(150).len(3072), 3840);
        assert_eq!(Scale::from_steps(180).len(2560), 3840);
        assert_eq!(Scale::from_steps(150).len(10), 13);
        // 1.15 is not exact in binary; the steps are.
        assert_eq!(Scale::from_steps(138).len(10), 12);
        assert_eq!(Scale::from_steps(150).len(0), 0);
    }

    #[test]
    fn enlarging_is_exact_for_the_offered_sizes() {
        let scale = Scale::from_steps(150);
        assert_eq!(scale.enlarged(100), scale);
        assert_eq!(scale.enlarged(125).factor(), 1.5625);
        assert_eq!(scale.enlarged(150).factor(), 1.875);
        // 3840 pixels stay 3840: 3072 logical, 2048 of them at 150 %.
        assert_eq!(scale.enlarged(150).len(2048), scale.len(3072));
    }

    #[test]
    fn neighbours_meet_and_hairlines_keep_their_thickness() {
        let _scale = enter(Scale::from_steps(150));
        for x in 0..40 {
            let a = rect(Rect {
                x,
                y: 0,
                width: 7,
                height: 1,
            });
            let b = rect(Rect {
                x: x + 7,
                y: x,
                width: 5,
                height: 1,
            });
            assert_eq!(a.x + a.width, b.x);
            assert_eq!((a.height, b.height), (1, 1));
        }
    }

    #[test]
    fn the_guard_restores_the_scale_before() {
        let outer = enter(Scale::whole(2));
        {
            let _inner = enter(Scale::from_steps(180));
            assert_eq!(px(10), 15);
        }
        assert_eq!(px(10), 20);
        drop(outer);
        assert_eq!(current(), Scale::ONE);
    }

    #[test]
    fn measured_text_never_comes_out_too_narrow() {
        let scale = Scale::from_steps(150);
        assert_eq!(scale.logical_ceil(101), 81);
        assert_eq!(scale.logical_round(101), 81);
        assert_eq!(scale.logical_ceil(100), 80);
    }
}
