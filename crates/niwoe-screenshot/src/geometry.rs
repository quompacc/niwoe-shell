//! Rectangles in logical pixels of one screen, and the area selection:
//! drawing a new one, moving it, pulling it at one of its eight handles,
//! and the same with the arrow keys. Pure; the Wayland side feeds it
//! pointer positions and keys.

use niwoe_tokens::Screenshot;

const T: Screenshot = Screenshot::DEFAULT;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect { x, y, w, h }
    }

    pub const fn right(self) -> i32 {
        self.x + self.w
    }

    pub const fn bottom(self) -> i32 {
        self.y + self.h
    }

    pub fn contains(self, x: f64, y: f64) -> bool {
        x >= f64::from(self.x)
            && x < f64::from(self.right())
            && y >= f64::from(self.y)
            && y < f64::from(self.bottom())
    }

    pub fn is_empty(self) -> bool {
        self.w <= 0 || self.h <= 0
    }

    /// The part of `self` inside `other`, empty when they do not meet.
    pub fn intersect(self, other: Rect) -> Rect {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let r = self.right().min(other.right());
        let b = self.bottom().min(other.bottom());
        Rect::new(x, y, (r - x).max(0), (b - y).max(0))
    }

    /// The rectangle spanned by two corners, in any order.
    pub fn spanning(a: (i32, i32), b: (i32, i32)) -> Rect {
        let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
        let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
        Rect::new(x0, y0, x1 - x0, y1 - y0)
    }

    /// Moved by `(dx, dy)`, but kept inside `bounds` (size unchanged as far
    /// as it fits).
    pub fn moved_within(self, dx: i32, dy: i32, bounds: Rect) -> Rect {
        let w = self.w.min(bounds.w);
        let h = self.h.min(bounds.h);
        let x = (self.x + dx).clamp(bounds.x, bounds.right() - w);
        let y = (self.y + dy).clamp(bounds.y, bounds.bottom() - h);
        Rect::new(x, y, w, h)
    }

    /// Scaled to physical pixels (rounded outwards at the far edges).
    pub fn scaled(self, scale: f64) -> Rect {
        let x = (f64::from(self.x) * scale).round() as i32;
        let y = (f64::from(self.y) * scale).round() as i32;
        let r = (f64::from(self.right()) * scale).round() as i32;
        let b = (f64::from(self.bottom()) * scale).round() as i32;
        Rect::new(x, y, r - x, b - y)
    }
}

/// The eight handles of a selection, clockwise from the top left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handle {
    TopLeft,
    Top,
    TopRight,
    Right,
    BottomRight,
    Bottom,
    BottomLeft,
    Left,
}

impl Handle {
    pub const ALL: [Handle; 8] = [
        Handle::TopLeft,
        Handle::Top,
        Handle::TopRight,
        Handle::Right,
        Handle::BottomRight,
        Handle::Bottom,
        Handle::BottomLeft,
        Handle::Left,
    ];

    /// Where the handle sits on `r`.
    pub fn point(self, r: Rect) -> (i32, i32) {
        let (cx, cy) = (r.x + r.w / 2, r.y + r.h / 2);
        match self {
            Handle::TopLeft => (r.x, r.y),
            Handle::Top => (cx, r.y),
            Handle::TopRight => (r.right(), r.y),
            Handle::Right => (r.right(), cy),
            Handle::BottomRight => (r.right(), r.bottom()),
            Handle::Bottom => (cx, r.bottom()),
            Handle::BottomLeft => (r.x, r.bottom()),
            Handle::Left => (r.x, cy),
        }
    }

    /// Which edges it pulls: (left, top, right, bottom).
    fn edges(self) -> (bool, bool, bool, bool) {
        match self {
            Handle::TopLeft => (true, true, false, false),
            Handle::Top => (false, true, false, false),
            Handle::TopRight => (false, true, true, false),
            Handle::Right => (false, false, true, false),
            Handle::BottomRight => (false, false, true, true),
            Handle::Bottom => (false, false, false, true),
            Handle::BottomLeft => (true, false, false, true),
            Handle::Left => (true, false, false, false),
        }
    }
}

/// What a press under the pointer would do; the Wayland side shows the
/// matching pointer shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grip {
    New,
    Move,
    Resize(Handle),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Drag {
    New { anchor: (i32, i32) },
    Move { from: (i32, i32), start: Rect },
    Resize { handle: Handle, start: Rect },
}

/// The area selection on one screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Area {
    pub bounds: Rect,
    pub selection: Rect,
    /// The selection before a new one was started, back if the new one
    /// stays a click.
    before: Rect,
    drag: Option<Drag>,
}

fn point(x: f64, y: f64) -> (i32, i32) {
    (x.round() as i32, y.round() as i32)
}

impl Area {
    /// A screen `width` × `height`; the first selection lies in its middle.
    pub fn new(width: i32, height: i32) -> Area {
        let bounds = Rect::new(0, 0, width.max(1), height.max(1));
        let w = (bounds.w * T.initial_share / 1000).max(1);
        let h = (bounds.h * T.initial_share / 1000).max(1);
        let selection = Rect::new((bounds.w - w) / 2, (bounds.h - h) / 2, w, h);
        Area {
            bounds,
            selection,
            before: selection,
            drag: None,
        }
    }

    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// Whether the user chose it: no longer the first one in the middle.
    pub fn is_chosen(&self) -> bool {
        self.dragging() || self.selection != Area::new(self.bounds.w, self.bounds.h).selection
    }

    /// Start from `rect` (e.g. the window that was chosen before).
    pub fn select(&mut self, rect: Rect) {
        let rect = rect.intersect(self.bounds);
        if !rect.is_empty() {
            self.selection = rect;
        }
    }

    /// What a press at `(x, y)` would grab.
    pub fn grip_at(&self, x: f64, y: f64) -> Grip {
        let grab = f64::from(T.handle_grab);
        let near = Handle::ALL.into_iter().find(|h| {
            let (hx, hy) = h.point(self.selection);
            (f64::from(hx) - x).abs() <= grab && (f64::from(hy) - y).abs() <= grab
        });
        match near {
            Some(handle) => Grip::Resize(handle),
            None if self.selection.contains(x, y) => Grip::Move,
            None => Grip::New,
        }
    }

    pub fn press(&mut self, x: f64, y: f64) {
        let p = point(x, y);
        self.drag = Some(match self.grip_at(x, y) {
            Grip::Resize(handle) => Drag::Resize {
                handle,
                start: self.selection,
            },
            Grip::Move => Drag::Move {
                from: p,
                start: self.selection,
            },
            Grip::New => return self.begin(x, y),
        });
    }

    /// Start a new selection at `(x, y)`, whatever lies there: a press on a
    /// screen that shows no selection yet.
    pub fn begin(&mut self, x: f64, y: f64) {
        self.before = self.selection;
        self.drag = Some(Drag::New {
            anchor: point(x, y),
        });
    }

    /// The pointer moved with the button down; true when the selection
    /// changed.
    pub fn motion(&mut self, x: f64, y: f64) -> bool {
        let p = point(x, y);
        let p = (
            p.0.clamp(self.bounds.x, self.bounds.right()),
            p.1.clamp(self.bounds.y, self.bounds.bottom()),
        );
        let next = match self.drag {
            None => return false,
            Some(Drag::New { anchor }) => Rect::spanning(anchor, p),
            Some(Drag::Move { from, start }) => {
                start.moved_within(p.0 - from.0, p.1 - from.1, self.bounds)
            }
            Some(Drag::Resize { handle, start }) => resized(start, handle, p),
        };
        let changed = next != self.selection;
        self.selection = next;
        changed
    }

    /// The button went up. A new selection that stayed (almost) a click
    /// gives the old one back.
    pub fn release(&mut self) -> bool {
        let Some(drag) = self.drag.take() else {
            return false;
        };
        if matches!(drag, Drag::New { .. })
            && (self.selection.w < T.min_selection || self.selection.h < T.min_selection)
        {
            self.selection = self.before;
        }
        true
    }

    /// Arrow keys: move by `(dx, dy)`.
    pub fn nudge(&mut self, dx: i32, dy: i32) {
        self.selection = self.selection.moved_within(dx, dy, self.bounds);
    }

    /// Shift + arrow keys: the right and lower edge move, never below one
    /// pixel and never past the screen.
    pub fn grow(&mut self, dw: i32, dh: i32) {
        let s = self.selection;
        let w = (s.w + dw).clamp(1, self.bounds.right() - s.x);
        let h = (s.h + dh).clamp(1, self.bounds.bottom() - s.y);
        self.selection = Rect::new(s.x, s.y, w, h);
    }
}

/// `start` with the edges of `handle` pulled to `p`; edges pulled past the
/// opposite one swap sides.
fn resized(start: Rect, handle: Handle, p: (i32, i32)) -> Rect {
    let (left, top, right, bottom) = handle.edges();
    let mut x0 = start.x;
    let mut y0 = start.y;
    let mut x1 = start.right();
    let mut y1 = start.bottom();
    if left {
        x0 = p.0;
    }
    if right {
        x1 = p.0;
    }
    if top {
        y0 = p.1;
    }
    if bottom {
        y1 = p.1;
    }
    let r = Rect::spanning((x0, y0), (x1, y1));
    Rect::new(r.x, r.y, r.w.max(1), r.h.max(1))
}

#[cfg(test)]
#[path = "geometry_tests.rs"]
mod tests;
