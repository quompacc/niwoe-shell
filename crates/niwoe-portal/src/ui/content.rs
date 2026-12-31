//! The inside of the files card: where every shown item lies, as a list
//! (rows under column heads) or as a grid (folders as pills, then files as
//! tiles, draft board 02). Built when the listing, the view or the size
//! changes; drawing and the pointer only read it.

use super::widths::{Widths, NAME_LEAST};
use std::ops::Range;

use niwoe_tokens::FileDialog;

use super::layout::Rect;
use crate::files::browser::Browser;

const D: FileDialog = FileDialog::DEFAULT;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    List,
    Grid,
}

/// A way the keyboard moves the focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Left,
    Right,
    Up,
    Down,
    PageUp,
    PageDown,
    Home,
    End,
}

#[derive(Debug, Clone, Default)]
pub struct Content {
    pub grid: bool,
    /// The scrolling area, in window coordinates.
    pub viewport: Rect,
    /// The column heads of the list (empty in the grid).
    pub head: Rect,
    /// The line at the bottom of the card ("3 Dateien sind … ausgeblendet").
    pub note: Rect,
    /// Every shown item, by its index in `Browser::visible`, in content
    /// coordinates (0,0 = top left of the viewport, not scrolled).
    pub items: Vec<Rect>,
    /// Grid: where the captions "Ordner" and "Dateien" are (content y).
    pub folders_label: Option<f32>,
    pub files_label: Option<f32>,
    pub height: f32,
    /// A row above the files for a new folder's name (empty when none).
    pub lead: Rect,
}

impl Content {
    /// `pill_w` gives a folder pill's width for its name.
    pub fn build(
        mode: Mode,
        card: Rect,
        browser: &Browser,
        note: bool,
        pill_w: impl Fn(&str) -> f32,
    ) -> Content {
        let grid = mode == Mode::Grid;
        let pad = if grid { D.grid_pad } else { D.card_pad } as f32;
        let note_h = if note { D.head_height as f32 } else { 0.0 };
        let head_h = if grid { 0.0 } else { D.head_height as f32 };
        let inner = Rect::new(
            card.x + pad,
            card.y + pad,
            card.w - 2.0 * pad,
            card.h - 2.0 * pad,
        );
        let head = Rect::new(inner.x, inner.y, inner.w, head_h);
        let viewport = Rect::new(inner.x, head.bottom(), inner.w, inner.h - head_h - note_h);
        let note = Rect::new(inner.x, viewport.bottom(), inner.w, note_h);
        let mut content = Content {
            grid,
            viewport,
            head,
            note,
            items: Vec::with_capacity(browser.visible.len()),
            ..Content::default()
        };
        if grid {
            content.lay_grid(browser, pill_w);
        } else {
            let step = (D.row_height + D.row_gap) as f32;
            for i in 0..browser.visible.len() {
                content.items.push(Rect::new(
                    0.0,
                    i as f32 * step,
                    viewport.w,
                    D.row_height as f32,
                ));
            }
            content.height = (browser.visible.len() as f32 * step - D.row_gap as f32).max(0.0);
        }
        content
    }

    /// Make room above the column heads for the scope of a search;
    /// returns the row.
    pub fn add_scope(&mut self) -> Rect {
        let h = D.scope_height as f32;
        let row = Rect::new(self.head.x, self.head.y, self.head.w, h);
        let (head, v) = (self.head, self.viewport);
        if head.h > 0.0 {
            self.head = Rect::new(head.x, head.y + h, head.w, head.h);
        }
        self.viewport = Rect::new(v.x, v.y + h, v.w, v.h - h);
        row
    }

    /// Make room above the files for the new folder's row.
    pub fn add_lead(&mut self) {
        let step = (D.row_height + D.row_gap) as f32;
        let v = self.viewport;
        self.lead = Rect::new(v.x, v.y, v.w, D.row_height as f32);
        self.viewport = Rect::new(v.x, v.y + step, v.w, v.h - step);
    }

    fn lay_grid(&mut self, browser: &Browser, pill_w: impl Fn(&str) -> f32) {
        let w = self.viewport.w;
        let caps = D.caps_size + D.caps_below as f32 * 2.5;
        let gap = D.tile_pad as f32;
        let mut y = 0.0;
        let dirs =
            (0..browser.visible.len()).take_while(|&v| browser.entry(v).is_some_and(|e| e.dir));
        let mut x = 0.0;
        let pill_h = D.pill_small_height as f32;
        let mut any_dir = false;
        for v in dirs {
            if !any_dir {
                self.folders_label = Some(y);
                y += caps;
                any_dir = true;
            }
            let name = browser.entry(v).map_or("", |e| &e.name);
            let pw = pill_w(name).min(w);
            if x > 0.0 && x + pw > w {
                x = 0.0;
                y += pill_h + gap;
            }
            self.items.push(Rect::new(x, y, pw, pill_h));
            x += pw + gap;
        }
        if any_dir {
            y += pill_h + D.tile_gap as f32;
        }
        let first_file = self.items.len();
        if first_file < browser.visible.len() {
            self.files_label = Some(y);
            y += caps;
            let tile_gap = D.tile_gap as f32;
            let min = D.tile_min_width as f32;
            let cols = (((w + tile_gap) / (min + tile_gap)).floor() as usize).max(1);
            let tile_w = (w - tile_gap * (cols - 1) as f32) / cols as f32;
            let tile_h = tile_height();
            for (k, _) in (first_file..browser.visible.len()).enumerate() {
                let (row, col) = (k / cols, k % cols);
                self.items.push(Rect::new(
                    col as f32 * (tile_w + tile_gap),
                    y + row as f32 * (tile_h + tile_gap),
                    tile_w,
                    tile_h,
                ));
            }
            let rows = (browser.visible.len() - first_file).div_ceil(cols);
            y += rows as f32 * (tile_h + tile_gap) - tile_gap;
        } else if any_dir {
            y -= D.tile_gap as f32;
        }
        self.height = y.max(0.0);
    }

    pub fn max_scroll(&self) -> f32 {
        (self.height - self.viewport.h).max(0.0)
    }

    /// The scroll position that shows item `vis` (unchanged if it does).
    pub fn reveal(&self, vis: usize, scroll: f32) -> f32 {
        let Some(r) = self.items.get(vis) else {
            return scroll;
        };
        let top = if vis == 0 { 0.0 } else { r.y };
        let scroll = if top < scroll {
            top
        } else if r.bottom() > scroll + self.viewport.h {
            r.bottom() - self.viewport.h
        } else {
            scroll
        };
        scroll.clamp(0.0, self.max_scroll())
    }

    /// The items that can be seen at `scroll`.
    pub fn visible_range(&self, scroll: f32) -> Range<usize> {
        let bottom = scroll + self.viewport.h;
        let start = self.items.partition_point(|r| r.bottom() <= scroll);
        let end = self.items.partition_point(|r| r.y < bottom);
        start..end.max(start)
    }

    /// The item under the window point (`x`, `y`).
    pub fn hit(&self, x: f64, y: f64, scroll: f32) -> Option<usize> {
        if !self.viewport.contains(x, y) {
            return None;
        }
        let cx = (x as f32 - self.viewport.x) as f64;
        let cy = (y as f32 - self.viewport.y + scroll) as f64;
        self.visible_range(scroll)
            .find(|&i| self.items[i].contains(cx, cy))
    }

    /// Where the focus goes from `from` (None: the first item).
    pub fn step(&self, from: Option<usize>, step: Step) -> Option<usize> {
        let last = self.items.len().checked_sub(1)?;
        let Some(from) = from else {
            return Some(match step {
                Step::End => last,
                _ => 0,
            });
        };
        let from = from.min(last);
        let page = ((self.viewport.h / (D.row_height + D.row_gap) as f32) as usize).max(1);
        Some(match step {
            Step::Left => from.saturating_sub(1),
            Step::Right => (from + 1).min(last),
            Step::Home => 0,
            Step::End => last,
            Step::Up if !self.grid => from.saturating_sub(1),
            Step::Down if !self.grid => (from + 1).min(last),
            Step::PageUp if !self.grid => from.saturating_sub(page),
            Step::PageDown if !self.grid => (from + page).min(last),
            Step::Up | Step::PageUp => self.row_beside(from, false).unwrap_or(from),
            Step::Down | Step::PageDown => self.row_beside(from, true).unwrap_or(from),
        })
    }

    /// Grid: the item in the row above or below `from` nearest to it.
    fn row_beside(&self, from: usize, below: bool) -> Option<usize> {
        let r = self.items[from];
        let cx = r.x + r.w / 2.0;
        let row_y = self
            .items
            .iter()
            .map(|o| o.y)
            .filter(|&y| if below { y > r.y } else { y < r.y })
            .reduce(|a, b| if below { a.min(b) } else { a.max(b) })?;
        self.items
            .iter()
            .enumerate()
            .filter(|(_, o)| o.y == row_y)
            .min_by(|(_, a), (_, b)| {
                let da = (a.x + a.w / 2.0 - cx).abs();
                let db = (b.x + b.w / 2.0 - cx).abs();
                da.total_cmp(&db)
            })
            .map(|(i, _)| i)
    }
}

/// The columns of a list row `width` wide, from its left edge: the check
/// circle (only when several can be chosen), the icon, the name, the date
/// and the size (right-aligned at `size_right`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Columns {
    pub check_x: Option<f32>,
    pub icon_x: f32,
    pub name_x: f32,
    pub name_w: f32,
    pub date_x: f32,
    pub date_w: f32,
    pub size_right: f32,
}

impl Columns {
    pub fn new(width: f32, multiple: bool, own: Widths) -> Columns {
        let columns = Self::with(width, multiple, own);
        // In a small dialog the first widths.
        if columns.name_w < NAME_LEAST {
            let first = Widths::default();
            let less = Widths {
                date: own.date.min(first.date),
                size: own.size.min(first.size),
            };
            return Self::with(width, multiple, less);
        }
        columns
    }

    fn with(width: f32, multiple: bool, own: Widths) -> Columns {
        let pad = D.row_pad as f32;
        let gap = D.button_gap as f32;
        let check_x = multiple.then_some(pad);
        let icon_x = match check_x {
            Some(x) => x + D.check_size as f32 + gap,
            None => pad,
        };
        let name_x = icon_x + D.icon_slot as f32 + gap;
        let size_right = width - pad;
        let date_x = size_right - own.size - gap - own.date;
        Columns {
            check_x,
            icon_x,
            name_x,
            name_w: (date_x - gap - name_x).max(0.0),
            date_x,
            date_w: own.date,
            size_right,
        }
    }

    /// Of the name, the date and the size.
    pub fn widths(&self) -> Vec<f32> {
        let size = self.size_right - self.date_x - self.date_w - D.button_gap as f32;
        vec![self.name_w, self.date_w, size]
    }

    /// Where one column ends and the next begins.
    pub fn edges(&self) -> [f32; 2] {
        let half = D.button_gap as f32 / 2.0;
        [self.date_x - half, self.date_x + self.date_w + half]
    }
}

/// A tile: its pad, the picture box, the name and the size below it.
pub fn tile_height() -> f32 {
    (2 * D.tile_pad + D.thumb_height + D.tile_pad) as f32
        + niwoe_scene::draw::line_height(D.body_size)
        + niwoe_scene::draw::line_height(D.caption_size)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::filter::Filter;
    use crate::files::Entry;
    use std::sync::Arc;

    fn browser(dirs: usize, files: usize) -> Browser {
        let filters: Arc<[Filter]> = Vec::new().into();
        let mut b = Browser::new("/x".into(), filters, None);
        let g = b.start();
        let entry = |name: String, dir: bool| Entry {
            theme: None,
            key: name.clone().into(),
            name: name.into(),
            dir,
            size: 0,
            mtime: 0,
            mime: Arc::from(""),
            kind: Arc::from(""),
            hidden: false,
            filters: u64::MAX,
            date: "".into(),
            amount: "".into(),
            chosen: false,
            from: None,
            place: Box::from(""),
            hit: None,
            used: 0,
            stored: None,
            more: Default::default(),
        };
        let mut all: Vec<Entry> = (0..dirs).map(|i| entry(format!("d{i:03}"), true)).collect();
        all.extend((0..files).map(|i| entry(format!("f{i:03}"), false)));
        b.receive(g, all, true, None);
        b
    }

    #[test]
    fn a_list_scrolls_to_the_focus() {
        let b = browser(2, 40);
        let card = Rect::new(0.0, 0.0, 600.0, 400.0);
        let c = Content::build(Mode::List, card, &b, true, |_| 100.0);
        assert_eq!(c.items.len(), 42);
        assert!(c.max_scroll() > 0.0);
        assert_eq!(c.visible_range(0.0).start, 0);
        let s = c.reveal(41, 0.0);
        assert_eq!(s, c.max_scroll());
        assert!(c.visible_range(s).contains(&41));
        assert_eq!(c.reveal(0, s), 0.0);
        assert_eq!(c.step(Some(3), Step::Down), Some(4));
        assert_eq!(c.step(None, Step::Down), Some(0));
        assert_eq!(c.step(Some(41), Step::Down), Some(41));
        let first_row = c.viewport.y + 5.0;
        assert_eq!(c.hit(10.0, first_row as f64, 0.0), Some(0));
    }

    #[test]
    fn a_grid_puts_folders_in_pills_then_files_in_tiles() {
        let b = browser(3, 9);
        let card = Rect::new(0.0, 0.0, 700.0, 500.0);
        let c = Content::build(Mode::Grid, card, &b, false, |_| 150.0);
        assert!(c.folders_label.is_some() && c.files_label.is_some());
        let pills = &c.items[..3];
        assert!(pills.iter().all(|r| r.h == D.pill_small_height as f32));
        let tiles = &c.items[3..];
        let cols = tiles.iter().filter(|r| r.y == tiles[0].y).count();
        assert!(cols >= 3);
        assert_eq!(c.step(Some(3), Step::Down), Some(3 + cols));
        assert_eq!(c.step(Some(3 + cols), Step::Up), Some(3));
        assert_eq!(
            c.step(Some(3), Step::Up),
            Some(0),
            "from the tiles up into the pills"
        );
        assert_eq!(c.step(Some(4), Step::Left), Some(3));
    }
}
