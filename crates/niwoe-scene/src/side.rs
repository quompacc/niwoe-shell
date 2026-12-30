//! The rows of the left column.

use niwoe_tokens::{Color, Palette, Side, Typography};
use niwoe_ui::effect::Symbol;
use tiny_skia::PixmapMut;

use crate::draw::{symbol, text};
use crate::input::top_in;
use crate::kit::{round_fill, state_fill, text_fit, Rect};

const S: Side = Side::DEFAULT;

pub struct Row<'a> {
    pub sign: Symbol,
    pub ink: Color,
    pub name: &'a str,
    /// At the right edge.
    pub count: Option<(String, Color)>,
    /// How deep it lies.
    pub depth: usize,
    /// What the window shows.
    pub here: bool,
}

/// Where the sign of a row starts, by how deep it lies.
pub fn sign_at(depth: usize) -> f32 {
    (S.row_pad + depth.min(6) as i32 * S.indent) as f32
}

/// `touch`: the pointer is over it, it is held down.
pub fn paint(out: &mut PixmapMut, r: Rect, row: &Row, touch: (bool, bool), p: Palette) {
    if let Some(color) = state_fill(p, row.here, touch.0, touch.1) {
        round_fill(out, r, S.radius as f32, color);
    }
    let sizes = Typography::DEFAULT;
    let (body, small) = (sizes.body_size as f32, sizes.caption_size as f32);
    let pad = S.row_pad as f32;
    let x = r.x + sign_at(row.depth);
    symbol(out, row.sign, row.ink, S.icon, x, r.middle());
    let mut end = r.right() - pad;
    if let Some((count, ink)) = &row.count {
        end -= niwoe_ui::measure_text(count, small).0 as f32;
        text(out, count, small, end, top_in(r, small), *ink);
        end -= pad;
    }
    let x = x + S.icon as f32 + pad;
    text_fit(out, row.name, body, x, top_in(r, body), end - x, p.text);
}
