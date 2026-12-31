//! The buttons at the upper right of a window, drawn.

use niwoe_tokens::{Palette, WindowBar};
use tiny_skia::PixmapMut;

pub use niwoe_ui::window::{Button, Buttons};

use crate::draw::symbol;
use crate::kit::{capsule_fill, Rect};

const BAR: WindowBar = WindowBar::DEFAULT;

/// What a window's picture is drawn with.
pub struct Frame<'a, S> {
    pub style: &'a crate::Style,
    /// The ground of every window ([`niwoe_tokens::WindowBar::ground`]).
    pub ground: niwoe_tokens::Color,
    /// Canvases kept for the next picture.
    pub scratch: &'a mut S,
}

/// The buttons shown in a window `width` wide.
pub fn places(buttons: Buttons, width: f32) -> impl Iterator<Item = (Button, Rect)> {
    let top = (BAR.height - BAR.button) as f32 / 2.0;
    let side = BAR.button as f32;
    let places = buttons.places(width.round() as i32);
    places.map(move |(button, x)| (button, Rect::new(x as f32, top, side, side)))
}

pub fn at(buttons: Buttons, width: f32, x: f64, y: f64) -> Option<Button> {
    let hit = |(button, r): (Button, Rect)| r.contains(x, y).then_some(button);
    places(buttons, width).find_map(hit)
}

/// One of them; `touched`: under the pointer, pressed.
pub fn paint(
    out: &mut PixmapMut,
    p: Palette,
    (button, r): (Button, Rect),
    filled: bool,
    (hover, pressed): (bool, bool),
) {
    disc(out, p, button.symbol(filled), r, (hover, pressed));
}

/// A round button with its symbol, in the middle of its place `r`.
pub fn disc(
    out: &mut PixmapMut,
    p: Palette,
    sign: niwoe_ui::effect::Symbol,
    r: Rect,
    (hover, pressed): (bool, bool),
) {
    let side = BAR.disc as f32;
    let (x, y) = (r.x + (r.w - side) / 2.0, r.middle() - side / 2.0);
    let fill = WindowBar::disc_fill(p, hover, pressed);
    capsule_fill(out, Rect::new(x, y, side, side), fill);
    let x = r.x + (r.w - BAR.icon as f32) / 2.0;
    symbol(out, sign, p.text, BAR.icon, x, r.middle());
}
