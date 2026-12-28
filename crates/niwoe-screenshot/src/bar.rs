//! Where the control bar's parts go, in logical pixels of the screen, and
//! which button a click hits. Pure: text widths come from the caller, so
//! the layout is the same in tests and on screen. It is worked out again
//! only when the session changes, never per frame.

use crate::geometry::Rect;
use crate::session::{Kind, Session, Target};
use niwoe_i18n::t;
use niwoe_tokens::{Keycap, Screenshot, Typography};

const T: Screenshot = Screenshot::DEFAULT;
const K: Keycap = Keycap::DEFAULT;
pub const LABEL: f32 = Typography::DEFAULT.body_size as f32;
pub const CAPTION: f32 = Typography::DEFAULT.caption_size as f32;
pub const CAP_TEXT: f32 = Keycap::DEFAULT.text_size as f32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Target(Target),
    Kind(Kind),
    Pointer,
    Sound,
    Copy,
    Shutter,
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// The quiet ground of one button, or of those that belong together.
    Group,
    Button(Button),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placed {
    pub part: Part,
    pub rect: Rect,
}

/// How much of the labels fits on the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Room {
    Wide,
    /// The choices show no label.
    Compact,
    /// Only what takes the picture shows one.
    Tight,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bar {
    pub rect: Rect,
    /// Drawn in this order (groups before their buttons).
    pub parts: Vec<Placed>,
    pub room: Room,
}

/// Width of a text at `size`.
pub type Measure<'a> = &'a dyn Fn(&str, f32) -> i32;

pub fn cap_width(label: &str, measure: Measure) -> i32 {
    (measure(label, CAP_TEXT) + 2 * K.pad_x).max(K.min_width)
}

impl Button {
    /// Label (hidden where there is no room, see [`Room`]) and key.
    pub fn texts(self, kind: Kind) -> (&'static str, &'static str) {
        match self {
            Button::Target(Target::Area) => (t!("Area"), t!("A##key")),
            Button::Target(Target::Screen) => (t!("Screen"), t!("S##key")),
            Button::Target(Target::Window) => (t!("Window"), t!("W##key")),
            Button::Kind(Kind::Video) => (t!("Video"), "V"),
            Button::Kind(_) => (t!("Photo"), "V"),
            Button::Pointer => (t!("Pointer"), t!("P##key")),
            Button::Sound => (t!("Sound##recording"), t!("O##key")),
            Button::Copy => (t!("Copy"), t!("C##key")),
            Button::Shutter if kind == Kind::Share => (t!("Share##screen"), "Enter"),
            Button::Shutter => (t!("Take##picture"), "Enter"),
            Button::Cancel => (t!("Cancel"), "Esc"),
        }
    }

    /// What the pill above it says while the pointer is on it.
    pub fn tip(self, kind: Kind) -> &'static str {
        match self {
            Button::Copy => t!("Copy, also with a right click"),
            _ => self.texts(kind).0,
        }
    }

    /// Whether the label shows.
    pub fn labelled(self, room: Room) -> bool {
        match self {
            Button::Shutter => true,
            Button::Cancel => false,
            Button::Copy => room != Room::Tight,
            _ => room == Room::Wide,
        }
    }

    pub fn switches(self) -> bool {
        matches!(self, Button::Pointer | Button::Sound)
    }

    fn width(self, kind: Kind, room: Room, measure: Measure) -> i32 {
        let mut w = 2 * T.button_pad + T.symbol_size as i32;
        if self.labelled(room) {
            w += T.item_gap + measure(self.texts(kind).0, LABEL);
        }
        if self.switches() {
            w += T.item_gap + T.switch_width;
        }
        w
    }
}

/// The bar for `session` on a screen `width` × `height`.
pub fn layout(session: &Session, width: i32, height: i32, measure: Measure) -> Bar {
    let within = |room| layout_in(room, session, (width, height), measure);
    let fits = |bar: &Bar| bar.rect.w <= width - 2 * T.bar_padding;
    [Room::Wide, Room::Compact]
        .into_iter()
        .map(within)
        .find(fits)
        .unwrap_or_else(|| within(Room::Tight))
}

/// The buttons in their order; those that belong together share a ground.
fn groups(session: &Session) -> Vec<Vec<Button>> {
    let kind = session.kind;
    let targets = [Target::Area, Target::Screen, Target::Window];
    let targets = targets.into_iter().filter(|t| session.offers(*t));
    let mut all = vec![targets.map(Button::Target).collect()];
    if kind != Kind::Share {
        if session.video_available {
            all.push(vec![Button::Kind(Kind::Photo), Button::Kind(Kind::Video)]);
        }
        all.push(vec![Button::Pointer]);
    }
    if kind == Kind::Video {
        all.push(vec![Button::Sound]);
    }
    if kind == Kind::Photo {
        all.push(vec![Button::Copy]);
    }
    all.extend([vec![Button::Shutter], vec![Button::Cancel]]);
    all
}

fn layout_in(room: Room, session: &Session, (width, height): (i32, i32), measure: Measure) -> Bar {
    let mut parts: Vec<Placed> = Vec::with_capacity(16);
    let h = T.button_height;
    let y = (T.bar_height - h) / 2;
    let mut x = T.bar_padding;
    for group in groups(session) {
        let ground = parts.len();
        let start = x;
        parts.push(Placed {
            part: Part::Group,
            rect: Rect::default(),
        });
        for button in group {
            let w = button.width(session.kind, room, measure);
            parts.push(Placed {
                part: Part::Button(button),
                rect: Rect::new(x, y, w, h),
            });
            x += w;
        }
        parts[ground].rect = Rect::new(start, y, x - start, h);
        x += T.bar_gap;
    }
    x += T.bar_padding - T.bar_gap;

    // Centred at the bottom; the parts were laid out from the bar's left.
    let bar = Rect::new(
        (width - x) / 2,
        height - T.bar_bottom - T.bar_height,
        x,
        T.bar_height,
    );
    for p in &mut parts {
        p.rect.x += bar.x;
        p.rect.y += bar.y;
    }
    Bar {
        rect: bar,
        parts,
        room,
    }
}

impl Bar {
    pub fn hit(&self, x: f64, y: f64) -> Option<Button> {
        self.parts.iter().find_map(|p| match p.part {
            Part::Button(b) if p.rect.contains(x, y) => Some(b),
            _ => None,
        })
    }

    /// The pill above `button` with its name and key.
    pub fn tip_rect(&self, button: Button, kind: Kind, measure: Measure) -> Option<Rect> {
        let mut parts = self.parts.iter();
        let of = parts.find(|p| p.part == Part::Button(button))?.rect;
        let cap = cap_width(button.texts(kind).1, measure);
        let w = measure(button.tip(kind), CAPTION) + T.pill_gap + cap + 2 * T.pill_padding;
        Some(self.above(of.x + of.w / 2, w))
    }

    /// A pill `w` wide above the bar, around `middle`.
    fn above(&self, middle: i32, w: i32) -> Rect {
        let last = (self.rect.right() - w).max(self.rect.x);
        let x = (middle - w / 2).clamp(self.rect.x, last);
        Rect::new(
            x,
            self.rect.y - T.hint_gap - T.pill_height,
            w,
            T.pill_height,
        )
    }

    /// The pill above the bar for [`hint`].
    pub fn hint_rect(&self, text: &str, measure: Measure) -> Rect {
        let w = measure(text, CAPTION) + 2 * T.pill_padding;
        self.above(self.rect.x + self.rect.w / 2, w)
    }

    pub fn contains(&self, x: f64, y: f64) -> bool {
        self.rect.contains(x, y)
    }
}

/// What nobody could know from looking: how a recording ends, and that
/// another program asks.
pub fn hint(session: &Session) -> Option<&'static str> {
    match session.kind {
        Kind::Photo => None,
        Kind::Video => Some(t!("Finish: Print or Stop in the panel")),
        Kind::Share => Some(t!("Another program wants to show it to others")),
    }
}

#[cfg(test)]
#[path = "bar_tests.rs"]
mod tests;
