//! A bar of a few words, one of them chosen.

use niwoe_tokens::{Form, Palette, Radius, Typography};
use tiny_skia::PixmapMut;

use crate::draw::text_centered;
use crate::input::top_in;
use crate::kit::{button_ground, round_fill, state_fill, Rect};

/// The place of one of `n` parts of the bar.
pub fn part(bar: Rect, n: usize, i: usize) -> Rect {
    let inset = Form::DEFAULT.segments_inset as f32;
    let w = (bar.w - 2.0 * inset) / n as f32;
    let (x, y) = (bar.x + inset + i as f32 * w, bar.y + inset);
    Rect::new(x, y, w, bar.h - 2.0 * inset)
}

/// `touch` tells of a part: the pointer is over it, it is held down.
pub fn paint(
    out: &mut PixmapMut,
    bar: Rect,
    words: &[&str],
    chosen: Option<usize>,
    touch: impl Fn(usize) -> (bool, bool),
    p: Palette,
) {
    let radius = Radius::DEFAULT.md as f32;
    let inner = radius - Form::DEFAULT.segments_inset as f32;
    let size = Typography::DEFAULT.body_size as f32;
    round_fill(out, bar, radius, p.control().groove);
    for (i, word) in words.iter().enumerate() {
        let (r, touch) = (part(bar, words.len(), i), touch(i));
        if chosen == Some(i) {
            button_ground(out, p, r, inner, touch);
        } else if let Some(color) = state_fill(p, false, touch.0, touch.1) {
            round_fill(out, r, inner, color);
        }
        let ink = if chosen == Some(i) {
            p.text
        } else {
            p.text_dim
        };
        text_centered(out, word, size, r.x + r.w / 2.0, top_in(r, size), ink);
    }
}
