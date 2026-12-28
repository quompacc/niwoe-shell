//! A table in the window: its sheets, where cells lie, what is chosen.
//! Drawn in `render_book.rs`. A place is a column and a row, from nought.

use std::sync::Arc;

use niwoe_scene::keys::{Key, Mods};
use niwoe_scene::kit::Rect;

use crate::app::{Action, App, M};
use crate::edit::Pos;
use crate::find;

#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    pub column: u32,
    /// Shared: a file can say the same a million times.
    pub text: Arc<str>,
    /// A number: it stands at the right.
    pub right: bool,
    pub strong: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Row {
    pub number: u32,
    /// By their columns; only those that say something.
    pub cells: Vec<Cell>,
}

#[derive(Debug, Default)]
pub struct Sheet {
    pub name: String,
    pub rows: Vec<Row>,
    pub hidden: Vec<u32>,
    /// Widths the file gives to columns, the last word counts.
    pub widths: Vec<(std::ops::Range<u32>, f32)>,
    /// The width of all others.
    pub usual: Option<f32>,
    /// Left edges of the columns and the end of the last one; made when
    /// the sheet is first shown.
    edges: Vec<f32>,
    pub scroll: (f32, f32),
    /// The cell choosing began at, and the one it reaches to.
    pub picked: Option<(Place, Place)>,
}

pub type Place = (u32, u32);

#[derive(Default)]
pub struct Book {
    pub sheets: Vec<Sheet>,
    pub at: usize,
    /// Not all of it is there: it was too much.
    pub cut: bool,
}

/// More of a text than any column shows.
const SHOWN: usize = 1000;

impl Cell {
    /// What is drawn of its text: some hold whole books.
    pub fn shown(&self) -> &str {
        let end = self.text.char_indices().nth(SHOWN).map(|c| c.0);
        &self.text[..end.unwrap_or(self.text.len())]
    }
}

impl Row {
    /// Its cells as one text, for searching.
    fn line(&self) -> String {
        let cells: Vec<&str> = self.cells.iter().map(|c| &*c.text).collect();
        cells.join("\t")
    }
}

impl Sheet {
    /// What a file may write in any order and more than once.
    pub fn put_in_order(&mut self) {
        self.rows.sort_by_key(|r| r.number);
        self.rows.dedup_by(|next, first| {
            let same = next.number == first.number;
            if same {
                first.cells.append(&mut next.cells);
            }
            same
        });
        for row in &mut self.rows {
            row.cells.sort_by_key(|c| c.column);
            row.cells.dedup_by_key(|c| c.column);
        }
        self.hidden.sort_unstable();
        self.hidden.dedup();
        let hidden = &self.hidden;
        self.rows
            .retain(|r| hidden.binary_search(&r.number).is_err());
    }

    /// Rows and columns up to the last one that says something.
    pub fn extent(&self) -> Place {
        let columns = self.rows.iter().filter_map(|r| r.cells.last());
        let columns = columns.map(|c| c.column + 1).max().unwrap_or(0);
        (columns, self.rows.last().map_or(0, |r| r.number + 1))
    }

    /// `measure` tells how wide a text is.
    fn lay(&mut self, measure: &mut dyn FnMut(&Cell) -> f32) {
        if !self.edges.is_empty() {
            return;
        }
        let columns = self.extent().0 as usize;
        let mut widths = vec![self.usual.unwrap_or(M.grid_column as f32); columns];
        let mut given = vec![false; columns];
        for (range, width) in &self.widths {
            let (from, to) = (range.start as usize, (range.end as usize).min(columns));
            if from < to {
                widths[from..to].fill(*width);
                given[from..to].fill(true);
            }
        }
        // Numbers are never cut; texts only get more where the file is
        // silent.
        let most = M.grid_most as f32;
        // Many cells say the same.
        let mut last: Option<(&Arc<str>, bool, f32)> = None;
        for row in self.rows.iter().take(M.grid_measured) {
            for cell in &row.cells {
                let i = cell.column as usize;
                if widths[i] > 0.0 && (cell.right || !given[i]) {
                    let known = last.filter(|l| Arc::ptr_eq(l.0, &cell.text) && l.1 == cell.strong);
                    let own = known.map_or_else(|| measure(cell), |l| l.2);
                    last = Some((&cell.text, cell.strong, own));
                    let wants = own + 2.0 * M.grid_side as f32;
                    widths[i] = widths[i].max(wants.min(most));
                }
            }
        }
        let mut x = 0.0;
        self.edges.push(x);
        for width in widths {
            x += width.round();
            self.edges.push(x);
        }
    }

    pub fn columns(&self) -> u32 {
        self.edges.len().saturating_sub(1) as u32
    }

    /// Left edge and width.
    pub fn column(&self, column: u32) -> (f32, f32) {
        let i = column as usize;
        match (self.edges.get(i), self.edges.get(i + 1)) {
            (Some(a), Some(b)) => (*a, b - a),
            _ => (self.edges.last().copied().unwrap_or(0.0), 0.0),
        }
    }

    pub fn column_at(&self, x: f32) -> u32 {
        let i = self.edges.partition_point(|e| *e <= x).max(1) as u32 - 1;
        i.min(self.columns().saturating_sub(1))
    }

    /// The how manieth row in sight `number` is.
    pub fn line(&self, number: u32) -> u32 {
        number - self.hidden.partition_point(|h| *h < number) as u32
    }

    /// The row that is there.
    pub fn number(&self, line: u32) -> u32 {
        let mut number = line;
        loop {
            let next = line + self.hidden.partition_point(|h| *h <= number) as u32;
            if next == number {
                return number;
            }
            number = next;
        }
    }

    pub fn lines(&self) -> u32 {
        let rows = self.extent().1;
        self.line(rows)
    }

    pub fn row(&self, number: u32) -> Option<&Row> {
        let at = self.rows.binary_search_by_key(&number, |r| r.number);
        at.ok().map(|i| &self.rows[i])
    }

    /// Where searching begins: the chosen row, or the first in sight.
    pub fn first_row(&self) -> usize {
        let number = match self.chosen() {
            Some((from, _)) => from.1,
            None => self.number((self.scroll.1 / M.grid_row as f32) as u32),
        };
        self.rows.partition_point(|r| r.number < number)
    }

    fn width(&self) -> f32 {
        self.edges.last().copied().unwrap_or(0.0)
    }

    /// Smallest and largest column and row of what is chosen.
    pub fn chosen(&self) -> Option<(Place, Place)> {
        let (a, b) = self.picked?;
        Some(((a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0), a.1.max(b.1))))
    }

    /// Cells side by side with tabs between them, as other tables take it.
    fn copied(&self) -> String {
        let Some((from, to)) = self.chosen() else {
            return String::new();
        };
        let first = self.rows.partition_point(|r| r.number < from.1);
        let mut out = String::new();
        let mut number = from.1;
        for row in self.rows[first..].iter().take_while(|r| r.number <= to.1) {
            for _ in self.line(number)..self.line(row.number) {
                out.push('\n');
            }
            number = row.number;
            let mut column = from.0;
            for cell in &row.cells {
                if (from.0..=to.0).contains(&cell.column) {
                    out.extend(std::iter::repeat_n('\t', (cell.column - column) as usize));
                    column = cell.column;
                    out.push_str(&cell.text.replace(['\n', '\t'], " "));
                }
            }
        }
        out
    }
}

/// The name of a column: A, B … Z, AA.
pub fn letters(mut column: u32) -> String {
    let mut out = Vec::new();
    loop {
        out.push(char::from(b'A' + (column % 26) as u8));
        match (column / 26).checked_sub(1) {
            Some(next) => column = next,
            None => break,
        }
    }
    out.iter().rev().collect()
}

impl Book {
    pub fn sheet(&self) -> Option<&Sheet> {
        self.sheets.get(self.at)
    }

    pub fn sheet_mut(&mut self) -> Option<&mut Sheet> {
        self.sheets.get_mut(self.at)
    }
}

/// Where the names of the sheets stand.
pub struct Tabs {
    pub area: Rect,
    pub tabs: Vec<(usize, Rect)>,
}

impl App {
    /// The cells, without the heads of columns and rows.
    pub fn grid(&self) -> Rect {
        let top = (M.grid_top + M.grid_head) as f32;
        let left = M.grid_numbers as f32;
        let below = self.tabs().map_or(0.0, |t| t.area.h);
        let high = (self.height - top - below).max(0.0);
        Rect::new(left, top, (self.width - left).max(0.0), high)
    }

    /// The names of the sheets, when there are several: from the one on
    /// that lets the open one be seen.
    pub fn tabs(&self) -> Option<Tabs> {
        let book = self.book.as_ref().filter(|b| b.sheets.len() > 1)?;
        let h = M.grid_tabs as f32;
        let area = Rect::new(0.0, self.height - h, self.width, h);
        let pad = M.item_gap as f32;
        let wide = |i: usize| {
            let text = niwoe_ui::measure_text(&book.sheets[i].name, M.label).0;
            ((text + 2 * M.switch_side) as f32).min(M.grid_tab_most as f32)
        };
        let mut first = book.at;
        let mut used = 2.0 * pad + wide(first);
        while first > 0 && used + wide(first - 1) + pad <= self.width {
            first -= 1;
            used += wide(first) + pad;
        }
        let (mut x, high) = (pad, h - 2.0 * pad);
        let mut tabs = Vec::new();
        for i in first..book.sheets.len() {
            if x >= self.width {
                break;
            }
            let w = wide(i);
            tabs.push((i, Rect::new(x, area.y + pad, w, high)));
            x += w + pad;
        }
        Some(Tabs { area, tabs })
    }

    pub fn tab_at(&self, x: f64, y: f64) -> Option<usize> {
        let tabs = self.tabs()?.tabs;
        tabs.iter().find(|t| t.1.contains(x, y)).map(|t| t.0)
    }

    pub fn open_sheet(&mut self, at: usize) -> Action {
        if let Some(book) = &mut self.book {
            book.at = at.min(book.sheets.len().saturating_sub(1));
        }
        self.sync();
        self.look_up();
        Action::Redraw
    }

    pub fn lay_book(&mut self) {
        let App { book, faces, .. } = self;
        if let Some(sheet) = book.as_mut().and_then(Book::sheet_mut) {
            sheet.lay(&mut |cell| {
                let face = match cell.strong {
                    true => crate::faces::Face::Strong,
                    false => crate::faces::Face::Body,
                };
                faces.width(face, cell.shown(), M.grid_text)
            });
        }
        let reach = self.book_reach();
        if let Some(sheet) = self.book.as_mut().and_then(Book::sheet_mut) {
            sheet.scroll.0 = sheet.scroll.0.clamp(0.0, reach.0);
            sheet.scroll.1 = sheet.scroll.1.clamp(0.0, reach.1);
        }
    }

    /// How far one can scroll.
    pub fn book_reach(&self) -> (f32, f32) {
        let grid = self.grid();
        let Some(sheet) = self.book.as_ref().and_then(Book::sheet) else {
            return (0.0, 0.0);
        };
        let high = sheet.lines() as f32 * M.grid_row as f32;
        let more = M.grid_row as f32;
        let over = |all: f32, room: f32| if all > room { all + more - room } else { 0.0 };
        (over(sheet.width(), grid.w), over(high, grid.h))
    }

    pub fn book_scrolled(&mut self, sideways: bool, by: f32) -> bool {
        let reach = self.book_reach();
        let Some(sheet) = self.book.as_mut().and_then(Book::sheet_mut) else {
            return false;
        };
        let (now, most) = match sideways {
            true => (&mut sheet.scroll.0, reach.0),
            false => (&mut sheet.scroll.1, reach.1),
        };
        let to = (*now + by).clamp(0.0, most).round();
        std::mem::replace(now, to) != to
    }

    /// The cell under a point, or the nearest one.
    pub fn place_at(&self, x: f64, y: f64) -> Option<Place> {
        let grid = self.grid();
        let sheet = self.book.as_ref()?.sheet()?;
        let lines = sheet.lines();
        if lines == 0 || sheet.columns() == 0 {
            return None;
        }
        let x = (x as f32).clamp(grid.x, grid.right()) - grid.x + sheet.scroll.0;
        let y = (y as f32).clamp(grid.y, grid.bottom()) - grid.y + sheet.scroll.1;
        let line = (y / M.grid_row as f32) as u32;
        let number = sheet.number(line.min(lines - 1));
        Some((sheet.column_at(x), number))
    }

    pub fn press_book(&mut self, x: f64, y: f64, more: bool) -> Action {
        let place = self.place_at(x, y);
        let (grid, below) = (self.grid(), y as f32);
        let on_head = below < grid.y;
        let on_number = (x as f32) < grid.x;
        let Some(sheet) = self.book.as_mut().and_then(Book::sheet_mut) else {
            return Action::None;
        };
        let last = (
            sheet.columns().saturating_sub(1),
            sheet.extent().1.saturating_sub(1),
        );
        sheet.picked = place.map(|place| match (on_head, on_number) {
            // The corner chooses all, a head its column or row.
            (true, true) => ((0, 0), last),
            (true, false) => ((place.0, 0), (place.0, last.1)),
            (false, true) => ((0, place.1), (last.0, place.1)),
            _ => (sheet.picked.filter(|_| more).map_or(place, |p| p.0), place),
        });
        if !on_head && !on_number {
            self.drag = crate::point::Drag::Cells;
        }
        Action::Redraw
    }

    /// Choose up to the cell under the pointer.
    pub fn drag_cells(&mut self) {
        let (x, y) = self.pointer;
        let place = self.place_at(x, y);
        if let Some(sheet) = self.book.as_mut().and_then(Book::sheet_mut) {
            if let (Some(picked), Some(place)) = (&mut sheet.picked, place) {
                picked.1 = place;
            }
        }
    }

    pub fn book_key(&mut self, key: Key, mods: Mods) -> Action {
        let grid = self.grid();
        let Some(book) = &self.book else {
            return Action::None;
        };
        let (at, count) = (book.at, book.sheets.len());
        let Some(sheet) = book.sheet() else {
            return Action::None;
        };
        let (columns, lines) = (sheet.columns(), sheet.lines());
        let leaf = (grid.h / M.grid_row as f32).max(2.0) as i64 - 1;
        let now = sheet.picked.map_or((0, 0), |p| p.1);
        let begun = sheet.picked.is_some();
        let (mut column, mut line) = (i64::from(now.0), i64::from(sheet.line(now.1)));
        match key {
            Key::PageUp if mods.ctrl => return self.open_sheet(at.saturating_sub(1)),
            Key::PageDown if mods.ctrl => return self.open_sheet((at + 1).min(count - 1)),
            Key::Escape if begun => {
                if let Some(sheet) = self.book.as_mut().and_then(Book::sheet_mut) {
                    sheet.picked = None;
                }
                return Action::Redraw;
            }
            Key::Escape => return self.close(),
            _ if columns == 0 || lines == 0 => return Action::None,
            // The first key only shows where one is.
            Key::Left | Key::Right | Key::Up | Key::Down if !begun => {}
            Key::Left => column -= 1,
            Key::Right | Key::Tab => column += 1,
            Key::Up => line -= 1,
            Key::Down | Key::Enter => line += 1,
            Key::PageUp => line -= leaf,
            Key::PageDown | Key::Space => line += leaf,
            Key::Home => {
                column = 0;
                line = if mods.ctrl { 0 } else { line };
            }
            Key::End => {
                column = i64::from(columns) - 1;
                line = if mods.ctrl {
                    i64::from(lines) - 1
                } else {
                    line
                };
            }
            _ => return Action::None,
        }
        let column = column.clamp(0, i64::from(columns) - 1) as u32;
        let line = line.clamp(0, i64::from(lines) - 1) as u32;
        let to = (column, sheet.number(line));
        let from = sheet.picked.filter(|_| mods.shift).map_or(to, |p| p.0);
        self.pick_cells(from, to);
        Action::Redraw
    }

    pub fn pick_all_cells(&mut self) {
        if let Some(sheet) = self.book.as_mut().and_then(Book::sheet_mut) {
            let (columns, rows) = sheet.extent();
            if columns > 0 && rows > 0 {
                sheet.picked = Some(((0, 0), (columns - 1, rows - 1)));
            }
        }
    }

    /// Choose from one cell to another and bring the last into sight.
    fn pick_cells(&mut self, from: Place, to: Place) {
        let grid = self.grid();
        let Some(sheet) = self.book.as_mut().and_then(Book::sheet_mut) else {
            return;
        };
        sheet.picked = Some((from, to));
        let into = |scroll: f32, start: f32, long: f32, room: f32| {
            if start < scroll {
                start
            } else if start + long > scroll + room {
                (start + long - room).min(start)
            } else {
                scroll
            }
        };
        let (x, w) = sheet.column(to.0);
        let high = M.grid_row as f32;
        let y = sheet.line(to.1) as f32 * high;
        sheet.scroll = (
            into(sheet.scroll.0, x, w, grid.w),
            into(sheet.scroll.1, y, high, grid.h),
        );
        self.lay_book();
    }

    pub fn copied_cells(&self) -> String {
        let sheet = self.book.as_ref().and_then(Book::sheet);
        sheet.map_or_else(String::new, Sheet::copied)
    }

    // ---- searching ----

    /// Places found: the row as it is kept, and bytes of its line.
    pub fn book_places(&self, needle: &str) -> Vec<(Pos, Pos)> {
        let Some(sheet) = self.book.as_ref().and_then(Book::sheet) else {
            return Vec::new();
        };
        if needle.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        for (line, row) in sheet.rows.iter().enumerate() {
            let text = row.line();
            let places = find::places(&text, needle);
            out.extend(places.map(|(a, b)| (Pos { line, at: a }, Pos { line, at: b })));
            if out.len() >= find::MOST {
                out.truncate(find::MOST);
                break;
            }
        }
        out
    }

    fn cell_of(&self, place: Pos) -> Option<Place> {
        let row = self.book.as_ref()?.sheet()?.rows.get(place.line)?;
        let mut end = 0;
        let cell = row.cells.iter().find(|c| {
            end += c.text.len() + 1;
            place.at < end
        })?;
        Some((cell.column, row.number))
    }

    pub fn show_found_cell(&mut self, place: Pos) {
        if let Some(to) = self.cell_of(place) {
            self.pick_cells(to, to);
        }
    }
}

#[cfg(test)]
#[path = "book_tests.rs"]
pub mod tests;
