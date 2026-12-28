//! Where the control bar's parts go, in logical pixels of the screen, and
//! which button a click hits. Pure: text widths come from the caller, so
//! the layout is the same in tests and on screen. It is worked out again
//! only when the session changes, never per frame.

use crate::geometry::Rect;
use crate::session::{Kind, Session, Target};
use niwoe_i18n::{mark, t, tr};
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
    /// The quiet pill behind the segments or the photo/video pair.
    Group,
    Divider,
    Button(Button),
    /// The key cap after the photo/video pair.
    Cap(&'static str),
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
    /// The segments and switches show no label.
    Compact,
    /// Only what takes the picture shows one, and nothing shows its key.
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
    /// Label (hidden where there is no room, see [`Room`]) and key cap.
    pub fn texts(self, kind: Kind) -> (&'static str, &'static str) {
        match self {
            Button::Target(Target::Area) => (t!("Area"), t!("A##key")),
            Button::Target(Target::Screen) => (t!("Screen"), t!("S##key")),
            Button::Target(Target::Window) => (t!("Window"), t!("W##key")),
            Button::Kind(_) => ("", ""),
            Button::Pointer => (t!("Pointer"), t!("P##key")),
            Button::Sound => (t!("Sound##recording"), t!("O##key")),
            Button::Copy => (t!("Copy"), t!("C##key")),
            Button::Shutter => match kind {
                Kind::Photo => (t!("Take photo"), "Enter"),
                Kind::Video => (t!("Start recording"), "Enter"),
                Kind::Share => (t!("Share##screen"), "Enter"),
            },
            Button::Cancel => ("", "Esc"),
        }
    }

    /// Whether the label shows.
    pub fn labelled(self, room: Room) -> bool {
        match self {
            Button::Shutter => true,
            Button::Copy => room != Room::Tight,
            Button::Kind(_) | Button::Cancel => false,
            _ => room == Room::Wide,
        }
    }

    fn width(self, kind: Kind, room: Room, measure: Measure) -> i32 {
        let (label, cap) = self.texts(kind);
        let sym = T.symbol_size as i32;
        let label_w = if self.labelled(room) {
            measure(label, LABEL) + T.item_gap
        } else {
            0
        };
        let cap_w = cap_width(cap, measure);
        // Without its key a button ends after the gap before it
        let after = |gap: i32, left: i32, right: i32| match room {
            Room::Tight => left.max(gap) - gap,
            _ => cap_w + right,
        };
        match self {
            Button::Kind(_) => T.segment_height,
            Button::Target(_) | Button::Copy => {
                T.segment_pad_left
                    + sym
                    + T.item_gap
                    + label_w
                    + after(T.item_gap, T.segment_pad_left, T.segment_pad_right)
            }
            Button::Pointer | Button::Sound => {
                T.segment_pad_left
                    + sym
                    + T.item_gap
                    + label_w
                    + T.switch_width
                    + T.item_gap
                    + after(T.item_gap, T.segment_pad_left, T.segment_pad_right)
            }
            Button::Shutter => {
                T.shutter_pad_left
                    + sym
                    + T.shutter_gap
                    + measure(label, LABEL)
                    + T.shutter_gap
                    + after(T.shutter_gap, T.shutter_pad_left, T.shutter_pad_right)
            }
            Button::Cancel => {
                T.cancel_pad_left
                    + sym
                    + T.item_gap
                    + after(T.item_gap, T.cancel_pad_left, T.segment_pad_right)
            }
        }
    }

    fn height(self) -> i32 {
        match self {
            Button::Shutter => T.shutter_height,
            _ => T.segment_height,
        }
    }
}

/// The bar for `session` on a screen `width` × `height`.
pub fn layout(session: &Session, width: i32, height: i32, measure: Measure) -> Bar {
    let room = if width < T.compact_below {
        Room::Compact
    } else {
        Room::Wide
    };
    let bar = layout_in(room, session, (width, height), measure);
    if bar.rect.w <= width - 2 * T.bar_padding {
        return bar;
    }
    layout_in(Room::Tight, session, (width, height), measure)
}

fn layout_in(room: Room, session: &Session, (width, height): (i32, i32), measure: Measure) -> Bar {
    let kind = session.kind;
    let mut parts: Vec<Placed> = Vec::with_capacity(16);
    let mut x = T.bar_padding;
    let mid = T.bar_height / 2;
    let mut button = |parts: &mut Vec<Placed>, x: &mut i32, b: Button| {
        let (w, h) = (b.width(kind, room, measure), b.height());
        parts.push(Placed {
            part: Part::Button(b),
            rect: Rect::new(*x, mid - h / 2, w, h),
        });
        *x += w;
    };
    let group = |parts: &mut Vec<Placed>,
                 x: &mut i32,
                 buttons: &[Button],
                 button: &mut dyn FnMut(&mut Vec<Placed>, &mut i32, Button)| {
        let at = parts.len();
        let start = *x;
        parts.push(Placed {
            part: Part::Group,
            rect: Rect::default(),
        });
        *x += T.group_inset;
        for (i, b) in buttons.iter().enumerate() {
            if i > 0 {
                *x += T.group_gap;
            }
            button(parts, x, *b);
        }
        *x += T.group_inset;
        let h = T.segment_height + 2 * T.group_inset;
        parts[at].rect = Rect::new(start, mid - h / 2, *x - start, h);
    };
    let divider = |parts: &mut Vec<Placed>, x: &mut i32| {
        *x += T.bar_gap;
        parts.push(Placed {
            part: Part::Divider,
            rect: Rect::new(*x, mid - T.divider_height / 2, 1, T.divider_height),
        });
        *x += 1 + T.bar_gap;
    };

    let targets: Vec<Button> = [Target::Area, Target::Screen, Target::Window]
        .into_iter()
        .filter(|t| session.offers(*t))
        .map(Button::Target)
        .collect();
    group(&mut parts, &mut x, &targets, &mut button);
    divider(&mut parts, &mut x);
    let share = kind == Kind::Share;
    if session.video_available && !share {
        group(
            &mut parts,
            &mut x,
            &[Button::Kind(Kind::Photo), Button::Kind(Kind::Video)],
            &mut button,
        );
        if room != Room::Tight {
            x += T.item_gap;
            let w = cap_width("V", measure);
            parts.push(Placed {
                part: Part::Cap("V"),
                rect: Rect::new(x, mid - K.height / 2, w, K.height),
            });
            x += w;
        }
        x += T.bar_gap;
    }
    if !share {
        button(&mut parts, &mut x, Button::Pointer);
    }
    if kind == Kind::Video {
        x += T.bar_gap;
        button(&mut parts, &mut x, Button::Sound);
    }
    if !share {
        divider(&mut parts, &mut x);
    }
    if kind == Kind::Photo {
        button(&mut parts, &mut x, Button::Copy);
        x += T.bar_gap;
    }
    button(&mut parts, &mut x, Button::Shutter);
    x += T.bar_gap;
    button(&mut parts, &mut x, Button::Cancel);
    x += T.bar_padding;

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

    pub fn contains(&self, x: f64, y: f64) -> bool {
        self.rect.contains(x, y)
    }
}

/// The hint pill's items for the session (the first one is stronger when
/// `lead` is set).
pub fn hints(session: &Session) -> (&'static [&'static str], bool) {
    match (session.target, session.kind) {
        (Target::Area, Kind::Photo | Kind::Share) => (
            &[
                mark!("Drag: new area"),
                mark!("Drag inside: move"),
                mark!("Arrow keys move"),
                mark!("Shift + arrow changes the size"),
                mark!("Right click: only copy"),
            ],
            false,
        ),
        (Target::Area, Kind::Video) => (
            &[
                mark!("Drag: new area"),
                mark!("Drag inside: move"),
                mark!("Finish: Print or Stop in the panel"),
                mark!("Saved as MP4 in ~/Videos/Bildschirmvideos"),
            ],
            false,
        ),
        (Target::Window, Kind::Share) => (
            &[
                mark!("Another program wants to show it to others"),
                mark!("Click or Enter: this window"),
                mark!("Tab: next window"),
            ],
            true,
        ),
        (Target::Screen, Kind::Share) => (
            &[
                mark!("Another program wants to show it to others"),
                mark!("Click or Enter: this screen"),
            ],
            true,
        ),
        (Target::Window, _) => (
            &[
                mark!("Click or Enter: this window"),
                mark!("Tab: next window"),
                mark!("Right click: only copy"),
            ],
            false,
        ),
        (Target::Screen, Kind::Photo) => (
            &[
                mark!("Click or Enter: this screen"),
                mark!("Right click: only copy"),
            ],
            true,
        ),
        (Target::Screen, Kind::Video) => (
            &[
                mark!("Finish: Print or Stop in the panel"),
                mark!("Saved as MP4 in ~/Videos/Bildschirmvideos"),
            ],
            true,
        ),
    }
}

/// The hint pill above the bar: its width for the items (and the screen
/// line before them when `lead` is given).
pub fn hint_rect(bar: &Bar, items: &[&'static str], lead: Option<&str>, measure: Measure) -> Rect {
    let texts = lead.into_iter().chain(items.iter().map(|item| tr(item)));
    let (mut w, mut n) = (0, 0);
    for t in texts {
        w += measure(t, CAPTION);
        n += 1;
    }
    let w = w + (n - 1).max(0) * T.hint_item_gap + 2 * T.pill_padding;
    Rect::new(
        bar.rect.x + (bar.rect.w - w) / 2,
        bar.rect.y - T.hint_gap - T.pill_height,
        w,
        T.pill_height,
    )
}

#[cfg(test)]
#[path = "bar_tests.rs"]
mod tests;
