//! Where the parts of the window are (draft "NIWOE Musiksammlung"): the
//! left column, the middle, the queue at the right, the player's bar.
//! Pure geometry.

use niwoe_scene::kit::Rect;
use niwoe_scene::window::{Button, Buttons};
use niwoe_tokens::{Music, WindowBar};

const M: Music = Music::DEFAULT;

/// A part of the window the pointer can be on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Target {
    #[default]
    None,
    /// Free ground: moves the window.
    Ground,
    Search,
    Place(Place),
    NewList,
    Back,
    Item(usize),
    /// The cross of a music folder.
    Remove(usize),
    AddFolder,
    ReadAgain,
    PlayAll,
    ShuffleAll,
    /// A button of the window itself.
    Frame(Button),
    Queued(usize),
    /// The song that plays: to its album.
    Now,
    Shuffle,
    Previous,
    Toggle,
    Next,
    Queue,
    Seek,
    Volume,
    Menu(super::menu::Entry),
}

/// The entries of the left column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Albums,
    Artists,
    Songs,
    YouTube,
    List(usize),
    Folders,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Layout {
    pub width: f32,
    pub height: f32,
    pub frame: Buttons,
    pub side: Rect,
    pub search: Rect,
    /// The headings and what stands below them.
    pub collection: f32,
    pub lists: f32,
    /// How many rows of lists (and "Neue Liste") have room.
    pub list_rows: usize,
    pub folders: Rect,
    /// The middle without its margins: the title, and what scrolls.
    pub head: Rect,
    pub body: Rect,
    pub queue: Rect,
    pub queue_body: Rect,
    pub bar: Rect,
    pub now: Rect,
    /// Shuffle, back, play, on, queue.
    pub buttons: [Rect; 5],
    pub seek: Rect,
    pub volume: Rect,
}

pub const PLACES: [Place; 4] = [Place::Albums, Place::Artists, Place::Songs, Place::YouTube];
pub const KEYS: [Target; 5] = [
    Target::Shuffle,
    Target::Previous,
    Target::Toggle,
    Target::Next,
    Target::Queue,
];

impl Layout {
    pub fn new(width: i32, height: i32, queue: bool, frame: Buttons) -> Layout {
        let f = |v: i32| v as f32;
        let (w, h) = (f(width), f(height));
        let bar = Rect::new(0.0, h - f(M.bar), w, f(M.bar));
        let side = Rect::new(0.0, 0.0, f(M.side), bar.y);
        let pad = f(M.side_pad);
        // In one line with the buttons of the window.
        let top = f(WindowBar::DEFAULT.height - M.row) / 2.0;
        let inner = side.w - 2.0 * pad;
        let search = Rect::new(pad, top, inner, f(M.row));
        let step = f(M.row + M.row_gap);
        let heading = f(M.row);
        let collection = search.bottom() + f(M.gap) / 2.0;
        let lists = collection + heading + PLACES.len() as f32 * step + f(M.gap) / 2.0;
        let folders_h = f(M.row) + f(M.gap);
        let folders = Rect::new(pad, bar.y - pad - folders_h, inner, folders_h);
        let rows = ((folders.y - lists - heading) / step).floor().max(0.0);

        // Without room beside the middle the queue takes its place.
        let queue_w = match queue {
            false => 0.0,
            true if width - M.side - M.queue >= M.middle_min => f(M.queue),
            true => w - side.w,
        };
        let queue = Rect::new(w - queue_w, 0.0, queue_w, bar.y);
        let row = f(M.row);
        let queue_top = top + row + pad;
        let queue_body = Rect::new(
            queue.x + pad,
            queue_top,
            queue.w - 2.0 * pad,
            bar.y - queue_top,
        );

        let x = side.right() + f(M.pad_x);
        let room = queue.x - f(M.pad_x) - x;
        let end = (x + room).min(f(frame.start(width) - M.gap));
        let head = Rect::new(x, top, end - x, row);
        let below = head.bottom() + f(M.gap);
        let body = Rect::new(x, below, room, bar.y - below);

        // The bar: the song, the keys over the time, the volume.
        let edge = f(M.pad_y);
        let gap = f(M.cover_gap_y);
        let part = (w - 2.0 * edge - 2.0 * gap) / 3.5;
        let now = Rect::new(edge, bar.y, part, bar.h);
        let middle = Rect::new(now.right() + gap, bar.y, part * 1.5, bar.h);
        let button = f(M.button);
        let main = f(M.button_main);
        let between = f(M.cover_gap_y) / 2.5;
        let keys_w = 4.0 * button + main + 4.0 * between;
        let mut at = (middle.x + (middle.w - keys_w) / 2.0).round();
        let line = bar.y + (bar.h - main - M.icon as f32) / 2.0 + main / 2.0;
        let mut buttons = [Rect::default(); 5];
        for (i, r) in buttons.iter_mut().enumerate() {
            let size = if i == 2 { main } else { button };
            *r = Rect::new(at, line - size / 2.0, size, size);
            at += size + between;
        }
        let time = f(M.time);
        let seek = Rect::new(
            middle.x + time,
            line + main / 2.0,
            middle.w - 2.0 * time,
            M.icon as f32,
        );
        let volume = Rect::new(
            w - edge - f(M.volume),
            bar.middle() - M.icon as f32 / 2.0,
            f(M.volume),
            M.icon as f32,
        );
        Layout {
            width: w,
            height: h,
            frame,
            side,
            search,
            collection,
            lists,
            list_rows: rows as usize,
            folders,
            head,
            body,
            queue,
            queue_body,
            bar,
            now,
            buttons,
            seek,
            volume,
        }
    }

    /// The row of place `i` of the collection.
    pub fn place(&self, i: usize) -> Rect {
        self.side_row(self.collection, i)
    }

    /// Row `i` below "Wiedergabelisten".
    pub fn list(&self, i: usize) -> Rect {
        self.side_row(self.lists, i)
    }

    fn side_row(&self, top: f32, i: usize) -> Rect {
        let row = M.row as f32;
        let y = top + row + i as f32 * (row + M.row_gap as f32);
        Rect::new(self.search.x, y, self.search.w, row)
    }

    /// The share of a slider's width the pointer is at.
    pub fn share(slider: Rect, x: f64) -> f64 {
        ((x - f64::from(slider.x)) / f64::from(slider.w.max(1.0))).clamp(0.0, 1.0)
    }
}

/// Items in columns: albums, artists; a list is one column.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Grid {
    /// Where the first item starts, scrolled to the top.
    pub area: Rect,
    pub columns: usize,
    pub item: (f32, f32),
    pub gap: (f32, f32),
    pub count: usize,
}

impl Grid {
    pub fn covers(area: Rect, count: usize) -> Grid {
        let gap = (M.cover_gap_x as f32, M.cover_gap_y as f32);
        let columns = Self::columns(area.w, M.cover_min as f32, gap.0);
        let w = ((area.w - (columns - 1) as f32 * gap.0) / columns as f32).floor();
        Grid {
            area,
            columns,
            item: (w, w + M.cover_text as f32),
            gap,
            count,
        }
    }

    pub fn tiles(area: Rect, count: usize) -> Grid {
        let gap = M.tile_gap as f32;
        let columns = Self::columns(area.w, M.tile_min as f32, gap);
        let w = ((area.w - (columns - 1) as f32 * gap) / columns as f32).floor();
        Grid {
            area,
            columns,
            item: (w, M.tile as f32),
            gap: (gap, gap),
            count,
        }
    }

    pub fn rows(area: Rect, height: i32, count: usize) -> Grid {
        Grid {
            area,
            columns: 1,
            item: (area.w, height as f32),
            gap: (0.0, 0.0),
            count,
        }
    }

    fn columns(room: f32, least: f32, gap: f32) -> usize {
        (((room + gap) / (least + gap)).floor() as usize).max(1)
    }

    /// Item `i` with the content scrolled by `scroll`.
    pub fn rect(&self, i: usize, scroll: f32) -> Rect {
        let (row, column) = (i / self.columns.max(1), i % self.columns.max(1));
        Rect::new(
            self.area.x + column as f32 * (self.item.0 + self.gap.0),
            self.area.y + row as f32 * (self.item.1 + self.gap.1) - scroll,
            self.item.0,
            self.item.1,
        )
    }

    /// How far it can scroll.
    pub fn most(&self) -> f32 {
        let rows = self.count.div_ceil(self.columns.max(1)) as f32;
        let height = rows * (self.item.1 + self.gap.1);
        // Room below the last row, as at the top.
        (height + M.pad_y as f32 - self.gap.1 - self.area.h).max(0.0)
    }

    /// The items in view.
    pub fn visible(&self, scroll: f32) -> std::ops::Range<usize> {
        let step = self.item.1 + self.gap.1;
        if step <= 0.0 {
            return 0..0;
        }
        let first = (scroll / step).floor().max(0.0) as usize * self.columns;
        let last = ((scroll + self.area.h) / step).ceil().max(0.0) as usize * self.columns;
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
            .max(bottom + self.gap.1 - self.area.h)
            .min(top)
            .clamp(0.0, self.most())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parts_stay_in_the_window_and_apart() {
        for (w, h) in [
            (M.width, M.height),
            (M.min_width, M.min_height),
            (2560, 1400),
        ] {
            let all = Buttons {
                minimize: true,
                fill: true,
                ..Buttons::default()
            };
            for queue in [false, true] {
                let l = Layout::new(w, h, queue, all);
                let middle = l.queue.x > l.side.right();
                assert!(middle || (queue && w == M.min_width), "{w}");
                let room = (M.middle_min - 2 * M.pad_x) as f32;
                assert!(!middle || l.body.w >= room, "{w}");
                assert!(!middle || l.body.right() <= l.queue.x);
                assert!(l.queue.right() <= w as f32);
                assert!(l.now.right() < l.buttons[0].x);
                assert!(l.buttons[4].right() < l.volume.x);
                assert!(l.seek.right() < l.volume.x - M.icon as f32);
                assert!(l.seek.bottom() <= h as f32 && l.seek.y >= l.buttons[2].bottom());
                assert!(l.list(l.list_rows).y <= l.folders.y + M.row as f32);
                assert!(l.folders.bottom() < l.bar.y);
            }
        }
    }

    #[test]
    fn a_grid_finds_its_items_and_shows_the_last_one() {
        let area = Rect::new(236.0, 68.0, 940.0, 600.0);
        let g = Grid::covers(area, 23);
        assert_eq!(g.columns, 5);
        let r = g.rect(7, 0.0);
        assert_eq!(
            g.at(f64::from(r.x) + 5.0, f64::from(r.y) + 5.0, 0.0),
            Some(7)
        );
        let scroll = g.reveal(22, 0.0);
        assert!(scroll > 0.0 && scroll <= g.most());
        assert!(g.rect(22, scroll).bottom() <= area.bottom());
        assert!(g.visible(scroll).contains(&22));
        assert_eq!(g.reveal(0, scroll), 0.0);
        assert_eq!(Grid::covers(area, 0).visible(0.0), 0..0);
    }
}
