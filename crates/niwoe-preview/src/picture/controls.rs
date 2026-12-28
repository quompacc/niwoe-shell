//! What lies on the picture while the pointer moves: the bar of every
//! window of the preview, with the steps through the folder, the zoom, the
//! turn and the whole screen. Layout and drawing.

use niwoe_i18n::t;
use niwoe_scene::draw::{fill, line_height, rounded, symbol, text_centered};
use niwoe_scene::kit::{round_fill, state_fill, Rect};
use niwoe_scene::window::{self, Button, Buttons};
use niwoe_scene::Style;
use niwoe_tokens::{Preview, Viewer};
use niwoe_ui::effect::Symbol;
use tiny_skia::PixmapMut;

use crate::faces::{Face, Faces};
use crate::render::{bar_ground, shortened};

const M: Preview = Preview::DEFAULT;
const V: Viewer = Viewer::DEFAULT;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    /// A button of the window itself.
    Frame(Button),
    Previous,
    Next,
    Smaller,
    /// The zoom itself: fits the window, or shows the picture's own size.
    Zoom,
    Larger,
    Turn,
    Fullscreen,
}

/// What the controls say; drawn again only when it changes.
#[derive(Debug, Clone, PartialEq)]
pub struct Said {
    pub name: String,
    /// Which one of how many.
    pub place: Option<(usize, usize)>,
    /// `None` without a picture.
    pub percent: Option<u32>,
    pub window: (i32, i32),
    pub frame: Buttons,
    pub hover: Option<Item>,
    pub pressed: bool,
}

impl Said {
    fn count(&self) -> Option<String> {
        let (at, all) = self.place?;
        Some(t!("{page} of {pages}", page = at, pages = all))
    }
}

/// The bar and the buttons, all in the window's coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub area: Rect,
    name: Rect,
    pub buttons: Vec<(Item, Rect)>,
    count: Option<Rect>,
    dividers: Vec<f32>,
}

impl Layout {
    /// What helps least goes first when the window is narrow; the wheel and
    /// the keys do all of it anyway.
    pub fn new(said: &Said) -> Layout {
        let wants = niwoe_ui::measure_text(&said.name, M.label).0;
        let least = wants.min(M.name_room) as f32;
        let mut all = (0..5).map(|level| Layout::at(said, level));
        let fits = all.find(|l| l.name.w >= least);
        fits.unwrap_or_else(|| Layout::at(said, 4))
    }

    fn at(said: &Said, level: u8) -> Layout {
        let area = Rect::new(0.0, 0.0, said.window.0 as f32, M.bar as f32);
        let side = M.button as f32;
        let mut x = said.frame.start(said.window.0) as f32;
        // From the right end to the left.
        let mut put = |w: f32| {
            x -= w;
            Rect::new(x, area.middle() - side / 2.0, w, side)
        };
        let half = M.divider_room as f32 / 2.0;
        let words = |s: &str| (niwoe_ui::measure_text(s, M.label).0 + M.field_pad) as f32;
        let own = window::places(said.frame, area.w);
        let mut buttons: Vec<_> = own.map(|(b, r)| (Item::Frame(b), r)).collect();
        buttons.reverse();
        let mut dividers = Vec::new();
        if said.percent.is_some() {
            dividers.push((put(2.0 * half).x + half).round());
            buttons.push((Item::Fullscreen, put(side)));
            if level < 4 {
                buttons.push((Item::Turn, put(side)));
            }
            if level < 1 {
                buttons.push((Item::Larger, put(side)));
            }
            if level < 3 {
                buttons.push((Item::Zoom, put(words("1600 %"))));
            }
            if level < 1 {
                buttons.push((Item::Smaller, put(side)));
            }
        }
        let mut count = None;
        if let Some((_, all)) = said.place {
            dividers.push((put(2.0 * half).x + half).round());
            buttons.push((Item::Next, put(side)));
            if level < 2 {
                // As wide for every picture of the folder.
                count = Some(put(words(&t!(
                    "{page} of {pages}",
                    page = all,
                    pages = all
                ))));
            }
            buttons.push((Item::Previous, put(side)));
        }
        let from = area.x + M.bar_start as f32;
        Layout {
            area,
            name: Rect::new(from, area.y, x - M.field_pad as f32 - from, area.h),
            buttons,
            count,
            dividers,
        }
    }

    pub fn hit(&self, x: f64, y: f64) -> Option<Item> {
        let hit = |(item, r): &(Item, Rect)| r.contains(x, y).then_some(*item);
        self.buttons.iter().find_map(hit)
    }

    /// The pointer lies on the bar, not only on a button.
    pub fn covers(&self, x: f64, y: f64) -> bool {
        self.area.contains(x, y)
    }

    /// The part of the window the bar is drawn in: x, y, width, height.
    pub fn surface(&self, window: (i32, i32)) -> (i32, i32, i32, i32) {
        (0, 0, window.0, M.bar.min(window.1))
    }
}

fn sign(item: Item) -> Option<Symbol> {
    Some(match item {
        Item::Previous => Symbol::ChevronLeft,
        Item::Next => Symbol::ChevronRight,
        Item::Smaller => Symbol::Minus,
        Item::Larger => Symbol::Plus,
        Item::Turn => Symbol::Turn,
        Item::Fullscreen => Symbol::Fullscreen,
        Item::Zoom | Item::Frame(_) => return None,
    })
}

/// The bar, drawn where it lies in the window.
pub fn bar(out: &mut PixmapMut, layout: &Layout, said: &Said, style: &Style, faces: &mut Faces) {
    let p = style.palette;
    bar_ground(out, layout.area, p);
    let name = layout.name;
    if let Some(s) = shortened(faces, &said.name, name.w) {
        let (ascent, descent) = faces.line(Face::Body, M.label);
        let y = (name.middle() + (ascent - descent) / 2.0).round();
        faces.draw(out, Face::Strong, &s, M.label, name.x, y, p.text);
    }
    for x in &layout.dividers {
        let h = M.divider as f32;
        let line = Rect::new(*x, layout.area.middle() - h / 2.0, 1.0, h);
        round_fill(out, line, 0.0, p.border);
    }
    let words = |out: &mut PixmapMut, s: &str, r: Rect| {
        let top = r.y + (r.h - line_height(M.label)) / 2.0;
        text_centered(out, s, M.label, r.x + r.w / 2.0, top, p.text);
    };
    if let (Some(r), Some(count)) = (layout.count, said.count()) {
        words(out, &count, r);
    }
    for (item, r) in &layout.buttons {
        let hover = said.hover == Some(*item);
        let pressed = hover && said.pressed;
        if let Item::Frame(button) = *item {
            window::paint(out, p, (button, *r), said.frame.filled, (hover, pressed));
            continue;
        }
        if let Some(color) = state_fill(p, false, hover, pressed) {
            round_fill(out, *r, M.button_radius as f32, color);
        }
        match sign(*item) {
            Some(sign) => {
                let x = r.x + (r.w - M.icon as f32) / 2.0;
                symbol(out, sign, p.text, M.icon, x, r.middle());
            }
            None => words(out, &format!("{} %", said.percent.unwrap_or(0)), *r),
        }
    }
}

/// The window without a picture: what is wrong.
pub fn note(out: &mut PixmapMut, size: (i32, i32), said: &str, style: &Style) {
    let p = style.palette;
    let (w, h) = (size.0 as f32, size.1 as f32);
    if let Some(path) = rounded(0.0, 0.0, w, h, 0.0) {
        fill(out, &path, p.background);
    }
    let line = line_height(V.note_size);
    let (icon, gap) = (V.note_icon as f32, V.note_gap as f32);
    let top = (h - line - gap - icon) / 2.0;
    let x = (w - icon) / 2.0;
    symbol(
        out,
        Symbol::Image,
        p.text_dim,
        V.note_icon,
        x,
        top + icon / 2.0,
    );
    let said = niwoe_ui::truncate_to_fit(said, size.0 - 2 * V.note_gap, V.note_size);
    let top = top + icon + gap;
    text_centered(out, &said, V.note_size, w / 2.0, top, p.text_dim);
}

#[cfg(test)]
#[path = "controls_tests.rs"]
mod tests;
