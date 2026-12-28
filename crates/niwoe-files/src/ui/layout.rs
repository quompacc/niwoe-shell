//! Where the parts of the window are: the places at the left, the path
//! with its buttons, the files, the facts beside them. Pure geometry.

use niwoe_folder::browser::Sort;
use niwoe_folder::places::{Kind, Place};
use niwoe_i18n::t;
use niwoe_scene::kit::Rect;
use niwoe_scene::window::{self, Buttons};
use niwoe_tokens::Files;

use super::card::Button;
use super::context::Do;
use super::menu::Choice;

const M: Files = Files::DEFAULT;

/// A part of the window the pointer can be on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Target {
    #[default]
    None,
    /// Free ground: moves the window.
    Ground,
    Back,
    Forward,
    Search,
    Menu,
    /// A button of the window itself.
    Frame(window::Button),
    /// The field being typed in.
    Field,
    Crumb(usize),
    Place(usize),
    Recent,
    Trash,
    /// "Durchsuchen" in the network.
    Browse,
    Head(Sort),
    Item(usize),
    /// Beside the items: a frame around some starts here.
    Files,
    Scrollbar,
    Choice(Choice),
    /// In the menu, beside its entries.
    MenuGround,
    /// An entry of the right button's menu.
    Entry(Do),
    EntryGround,
    /// Parts of the open card, and all around them.
    Button(Button),
    Input(usize),
    Pick(usize),
    Switch(usize),
    Card,
    /// The cross of a task under way, "Rückgängig" beside what was done,
    /// and the rest of that card.
    Stop(usize),
    TakeBack,
    Task,
}

/// Whose files are laid out: the only ones, or those of one half.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Whole,
    Left,
    Right,
}

/// The buttons over the files, from the left. Those of the window follow.
pub const BUTTONS: [Target; 4] = [Target::Back, Target::Forward, Target::Search, Target::Menu];

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Layout {
    pub width: f32,
    pub height: f32,
    pub side: Rect,
    /// Path and files, from edge to edge.
    pub half: Rect,
    pub path: Rect,
    pub search: Rect,
    pub buttons: [Rect; 4],
    pub frame: Buttons,
    /// The heads of the list's columns.
    pub heads: Rect,
    pub files: Rect,
    pub details: Rect,
}

impl Layout {
    pub fn new(
        width: i32,
        height: i32,
        list: bool,
        details: bool,
        searching: bool,
        part: Part,
        frame: Buttons,
    ) -> Layout {
        let f = |v: i32| v as f32;
        let (w, h) = (f(width), f(height));
        // Where two folders have no room beside the places, those give way.
        let two = part != Part::Whole;
        let side = match two && width - M.side < 2 * M.files_min {
            true => 0,
            false => M.side,
        };
        // Without room beside the files the facts step back. Two folders
        // side by side are to stay wide enough for some columns.
        let files_min = if two { 4 * M.files_min } else { M.files_min };
        let beside = details && width - side - 3 * M.pad - M.details >= files_min;
        let side = Rect::new(0.0, 0.0, f(side), h);
        let facts_w = if beside { f(M.details) } else { 0.0 };
        let facts_x = w - f(M.pad) - facts_w;
        let end = if beside { facts_x } else { w };
        let middle = ((side.right() + end) / 2.0).round();
        let (from, to) = match part {
            Part::Whole => (side.right(), end),
            Part::Left => (side.right(), middle),
            Part::Right => (middle, end),
        };
        let half = Rect::new(from, 0.0, to - from, h);
        let button = f(M.button);
        let top = (f(M.head) - button) / 2.0;
        let mut buttons = [Rect::default(); 4];
        let end = f(frame.start(width));
        for (i, r) in buttons.iter_mut().enumerate() {
            *r = Rect::new(end - button * (4 - i) as f32, top, button, button);
        }
        let x = from + f(M.pad);
        let room = match part {
            Part::Left => (to - f(M.pad)).min(buttons[0].x),
            _ => buttons[0].x - f(M.tile_gap),
        };
        let room = room - x;
        let search_w = if searching {
            f(M.search).min(room * 0.55)
        } else {
            0.0
        };
        let search = Rect::new(x + room - search_w, top, search_w, button);
        let gap = if searching { f(M.tile_gap) } else { 0.0 };
        let path = Rect::new(x, top, room - search_w - gap, button);

        let below = f(M.head);
        let facts = Rect::new(facts_x, below, facts_w, (h - below - f(M.pad)).max(0.0));
        // Tiles bring their own pad, so pictures and path share one edge.
        let inset = if list { 0.0 } else { f(M.tile_pad) };
        let left = x - inset;
        let right = to - f(M.pad) + inset;
        let heads_h = if list { f(M.list_head) } else { 0.0 };
        let heads = Rect::new(left, below, right - left, heads_h);
        let files = Rect::new(left, heads.bottom(), heads.w, h - heads.bottom());
        Layout {
            width: w,
            height: h,
            side,
            half,
            path,
            search,
            buttons,
            frame,
            heads,
            files,
            details: facts,
        }
    }

    /// The strip at the right edge of the files that scrolls.
    pub fn scrollbar(&self) -> Rect {
        let x = self.files.right();
        Rect::new(x, self.files.y, self.half.right() - x, self.files.h)
    }

    /// The handle in it for files scrolled to `scroll` of `most`.
    pub fn handle(&self, scroll: f32, most: f32) -> Option<Rect> {
        if most <= 0.0 {
            return None;
        }
        let strip = self.scrollbar();
        let track = strip.h - M.pad as f32;
        let h = (track * strip.h / (strip.h + most)).max(M.scrollbar_min as f32);
        let w = M.scrollbar as f32;
        let y = strip.y + (track - h) * (scroll / most).clamp(0.0, 1.0);
        Some(Rect::new(strip.x + (strip.w - w) / 2.0, y, w, h))
    }
}

/// The columns of the list: name, date, size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Columns {
    pub name: f32,
    pub name_w: f32,
    /// Without room for it the date goes.
    pub date: Option<f32>,
    /// The right edge of the size.
    pub size: f32,
}

impl Columns {
    pub fn new(width: f32) -> Columns {
        let pad = M.place_pad as f32;
        let gap = M.pad as f32 / 2.0;
        let name = pad + M.row_sign as f32 + pad;
        let size = width - pad;
        let sizes = size - M.size as f32;
        let date = sizes - gap - M.date as f32;
        let date = (date - gap - name >= M.name_min as f32).then_some(date);
        Columns {
            name,
            name_w: (date.unwrap_or(sizes) - gap - name).max(0.0),
            date,
            size,
        }
    }
}

/// A row of the left column, scrolled to the top.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Row {
    Caption(&'static str, Rect),
    Place(usize, Rect),
    /// "Zuletzt verwendet", below the home folder.
    Recent(Rect),
    /// The trash, below the other places.
    Trash(Rect),
    /// "Durchsuchen", below the shares.
    Browse(Rect),
}

impl Row {
    pub fn rect(&self) -> Rect {
        match *self {
            Row::Caption(_, r) | Row::Place(_, r) | Row::Recent(r) | Row::Trash(r) => r,
            Row::Browse(r) => r,
        }
    }
}

pub fn rows(places: &[Place]) -> Vec<Row> {
    type Member = fn(Kind) -> bool;
    let groups: [(&'static str, Member); 4] = [
        (t!("PLACES"), |k| {
            !matches!(k, Kind::Bookmark | Kind::Device | Kind::Share)
        }),
        (t!("BOOKMARKS"), |k| k == Kind::Bookmark),
        (t!("DEVICES"), |k| k == Kind::Device),
        (t!("NETWORK"), |k| k == Kind::Share),
    ];
    let f = |v: i32| v as f32;
    let (x, w) = (f(M.side_pad), f(M.side - 2 * M.side_pad));
    let caption = niwoe_scene::draw::line_height(M.small);
    let mut y = f(M.side_top);
    let mut out = Vec::new();
    for (label, member) in groups {
        let mut inside = places.iter().enumerate().filter(|(_, p)| member(p.kind));
        let network = label == t!("NETWORK");
        let first = inside.next();
        if first.is_none() && !network {
            continue;
        }
        if !out.is_empty() {
            y += f(M.group_gap);
        }
        let label_x = x + f(M.place_pad);
        out.push(Row::Caption(label, Rect::new(label_x, y, w, caption)));
        y += caption + f(M.group_below);
        for (i, place) in first.into_iter().chain(inside) {
            out.push(Row::Place(i, Rect::new(x, y, w, f(M.place))));
            y += f(M.place + M.place_gap);
            if place.kind == Kind::Home {
                out.push(Row::Recent(Rect::new(x, y, w, f(M.place))));
                y += f(M.place + M.place_gap);
            }
        }
        if label == t!("PLACES") {
            out.push(Row::Trash(Rect::new(x, y, w, f(M.place))));
            y += f(M.place + M.place_gap);
        }
        if network {
            out.push(Row::Browse(Rect::new(x, y, w, f(M.place))));
        }
    }
    out
}

/// The items: tiles in columns, or rows in one.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Grid {
    pub area: Rect,
    pub columns: usize,
    pub item: (f32, f32),
    pub gap: f32,
    pub count: usize,
}

impl Grid {
    pub fn tiles(area: Rect, size: usize, count: usize) -> Grid {
        let gap = M.tile_gap as f32;
        let least = M.tiles[size.min(2)] as f32;
        let columns = (((area.w + gap) / (least + gap)).floor() as usize).max(1);
        let w = ((area.w - (columns - 1) as f32 * gap) / columns as f32).floor();
        let lines =
            niwoe_scene::draw::line_height(M.text) + niwoe_scene::draw::line_height(M.small);
        let pad = M.tile_pad as f32;
        let picture = ((w - 2.0 * pad) * M.tile_shape).round();
        Grid {
            area,
            columns,
            item: (w, (3.0 * pad + picture + lines).round()),
            gap,
            count,
        }
    }

    pub fn rows(area: Rect, count: usize) -> Grid {
        Grid {
            area,
            columns: 1,
            item: (area.w, M.row as f32),
            gap: 0.0,
            count,
        }
    }

    fn step(&self) -> f32 {
        self.item.1 + self.gap
    }

    /// Item `i` in the window, the files scrolled by `scroll`.
    pub fn rect(&self, i: usize, scroll: f32) -> Rect {
        let columns = self.columns.max(1);
        let (row, column) = (i / columns, i % columns);
        Rect::new(
            self.area.x + column as f32 * (self.item.0 + self.gap),
            self.area.y + row as f32 * self.step() - scroll,
            self.item.0,
            self.item.1,
        )
    }

    /// How far it can scroll.
    pub fn most(&self) -> f32 {
        let rows = self.count.div_ceil(self.columns.max(1)) as f32;
        // Room below the last row, as beside the files.
        (rows * self.step() - self.gap + M.pad as f32 - self.area.h).max(0.0)
    }

    pub fn visible(&self, scroll: f32) -> std::ops::Range<usize> {
        if self.count == 0 {
            return 0..0;
        }
        let first = (scroll / self.step()).floor().max(0.0) as usize * self.columns;
        let last = ((scroll + self.area.h) / self.step()).ceil().max(0.0) as usize * self.columns;
        first.min(self.count)..last.min(self.count)
    }

    pub fn at(&self, x: f64, y: f64, scroll: f32) -> Option<usize> {
        if !self.area.contains(x, y) {
            return None;
        }
        self.visible(scroll)
            .find(|&i| self.rect(i, scroll).contains(x, y))
    }

    /// The scroll that shows item `i`, nearest to `scroll`.
    pub fn reveal(&self, i: usize, scroll: f32) -> f32 {
        let r = self.rect(i, 0.0);
        let (top, bottom) = (r.y - self.area.y, r.bottom() - self.area.y);
        scroll
            .max(bottom + M.pad as f32 - self.area.h)
            .min(top)
            .clamp(0.0, self.most())
    }

    /// Whether item `i` touches the frame from `a` to `b` (content
    /// coordinates: the window's, not scrolled).
    pub fn touches(&self, i: usize, a: (f32, f32), b: (f32, f32)) -> bool {
        let r = self.rect(i, 0.0);
        let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
        let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
        r.x < x1 && r.right() > x0 && r.y < y1 && r.bottom() > y0
    }

    /// Where the focus goes from `from` by whole rows or single items.
    pub fn moved(&self, from: Option<usize>, by: isize, rows: bool) -> Option<usize> {
        let last = self.count.checked_sub(1)?;
        let Some(from) = from else { return Some(0) };
        let by = if rows { by * self.columns as isize } else { by };
        let to = from as isize + by;
        // Past the first or last row the focus stays in its column.
        if rows && to < 0 {
            return Some(from % self.columns.max(1));
        }
        Some((to.max(0) as usize).min(last))
    }

    /// The rows a page has.
    pub fn page(&self) -> isize {
        ((self.area.h / self.step().max(1.0)) as isize - 1).max(1)
    }
}

#[cfg(test)]
#[path = "layout_tests.rs"]
mod tests;
