//! Drawing a table: cells, the heads of columns and rows, the names of the
//! sheets.

use niwoe_scene::draw::rounded;
use niwoe_scene::draw::stroke;
use niwoe_scene::kit::{round_fill, state_fill, Rect};
use niwoe_tokens::{Color, FileDialog, Palette, Preview};
use tiny_skia::PixmapMut;

use crate::app::{App, M};
use crate::bar::Item;
use crate::book::{letters, Book, Cell};
use crate::faces::{Face, Faces};

pub fn book(out: &mut PixmapMut, app: &mut App, p: Palette) {
    let (grid, tabs) = (app.grid(), app.tabs());
    let (width, hover) = (app.width, app.hover);
    let found = app.search.as_ref().is_some_and(|s| !s.found.is_empty());
    let needle = app.search.as_ref().filter(|_| found);
    let needle = needle.map(|s| s.field.text.clone());
    let App { book, faces, .. } = app;
    let Some(book) = book else { return };
    if let Some(sheet) = book.sheet() {
        cells(out, book, faces, grid, needle.as_deref(), p);
        let high = M.grid_row as f32;
        // Heads lie over what is scrolled beneath them.
        let top = Rect::new(0.0, 0.0, width, grid.y);
        round_fill(out, top, 0.0, p.background);
        let side = Rect::new(0.0, grid.y, grid.x, grid.h);
        round_fill(out, side, 0.0, p.background);
        let head = Rect::new(0.0, grid.y - M.grid_head as f32, width, M.grid_head as f32);
        round_fill(out, head, 0.0, FileDialog::fill(p));
        round_fill(out, side, 0.0, FileDialog::fill(p));
        let chosen = sheet.chosen();
        let ink = |on: bool| if on { p.text } else { p.text_dim };
        let (first, _) = seen_columns(book, grid);
        for column in first..sheet.columns() {
            let (x, w) = sheet.column(column);
            let x = grid.x + x - sheet.scroll.0;
            if x > grid.right() {
                break;
            }
            let on = chosen.is_some_and(|(a, b)| (a.0..=b.0).contains(&column));
            let r = Rect::new(x, head.y, w, head.h);
            let r = within(r, grid.x);
            middle(out, faces, &letters(column), r, ink(on));
            line(out, Rect::new(x + w - 1.0, head.y, 1.0, head.h), grid, p);
        }
        for (number, y) in seen_rows(book, grid) {
            let on = chosen.is_some_and(|(a, b)| (a.1..=b.1).contains(&number));
            let r = within_rows(Rect::new(0.0, y, grid.x, high), grid);
            middle(out, faces, &(number + 1).to_string(), r, ink(on));
        }
        let corner = Rect::new(0.0, head.y, grid.x, head.h);
        round_fill(out, corner, 0.0, p.background);
        round_fill(out, corner, 0.0, FileDialog::fill(p));
    }
    let Some(tabs) = tabs else { return };
    round_fill(out, tabs.area, 0.0, p.background);
    let edge = Rect::new(0.0, tabs.area.y, width, 1.0);
    round_fill(out, edge, 0.0, FileDialog::selected(p));
    for (i, r) in tabs.tabs {
        let hover = hover == Some(Item::Tab(i));
        if let Some(color) = state_fill(p, i == book.at, hover, false) {
            round_fill(out, r, M.button_radius as f32, color);
        }
        let color = if i == book.at { p.text } else { p.text_dim };
        middle(out, faces, &book.sheets[i].name, r, color);
    }
}

fn line(out: &mut PixmapMut, r: Rect, grid: Rect, p: Palette) {
    if r.x >= grid.x {
        round_fill(out, r, 0.0, FileDialog::selected(p));
    }
}

/// The part of `r` right of `left`.
fn within(r: Rect, left: f32) -> Rect {
    let x = r.x.max(left);
    Rect::new(x, r.y, (r.right() - x).max(0.0), r.h)
}

/// The number of a row that is cut goes with the part in sight.
fn within_rows(r: Rect, grid: Rect) -> Rect {
    let y = r.y.max(grid.y);
    let end = r.bottom().min(grid.bottom());
    if end - y < r.h * 0.7 {
        return Rect::new(r.x, y, 0.0, 0.0);
    }
    r
}

fn baseline(faces: &Faces, middle: f32, size: f32) -> f32 {
    let (ascent, descent) = faces.line(Face::Body, size);
    (middle + (ascent - descent) / 2.0).round()
}

/// A short text in the middle of `r`, if it fits.
fn middle(out: &mut PixmapMut, faces: &mut Faces, text: &str, r: Rect, color: Color) {
    let text = cut(faces, Face::Body, text, M.small, r.w - 4.0);
    let w = faces.width(Face::Body, &text, M.small);
    if text.is_empty() {
        return;
    }
    let y = baseline(faces, r.middle(), M.small);
    faces.draw(
        out,
        Face::Body,
        &text,
        M.small,
        r.x + (r.w - w) / 2.0,
        y,
        color,
    );
}

/// As much of `text` as `room` holds.
fn cut(faces: &mut Faces, face: Face, text: &str, size: f32, room: f32) -> String {
    if faces.width(face, text, size) <= room {
        return text.to_owned();
    }
    let dots = faces.width(face, "…", size);
    let mut used = dots;
    let mut end = 0;
    if used > room {
        return String::new();
    }
    for (i, c) in text.char_indices() {
        used += faces.width(face, c.encode_utf8(&mut [0; 4]), size);
        if used > room {
            break;
        }
        end = i + c.len_utf8();
    }
    match end {
        0 => String::new(),
        _ => format!("{}…", text[..end].trim_end()),
    }
}

fn seen_columns(book: &Book, grid: Rect) -> (u32, u32) {
    let Some(sheet) = book.sheet().filter(|s| s.columns() > 0) else {
        return (0, 0);
    };
    let first = sheet.column_at(sheet.scroll.0);
    (first, sheet.column_at(sheet.scroll.0 + grid.w))
}

/// Numbers and upper edges of the rows in sight.
fn seen_rows(book: &Book, grid: Rect) -> impl Iterator<Item = (u32, f32)> + '_ {
    let high = M.grid_row as f32;
    let sheet = book.sheet();
    let down = sheet.map_or(0.0, |s| s.scroll.1);
    let first = (down / high) as u32;
    let last = ((down + grid.h) / high).ceil() as u32;
    let last = last.min(sheet.map_or(0, |s| s.lines()));
    (first..last).filter_map(move |line| {
        let y = grid.y + (f64::from(line) * f64::from(high) - f64::from(down)) as f32;
        Some((sheet?.number(line), y))
    })
}

fn cells(
    out: &mut PixmapMut,
    book: &Book,
    faces: &mut Faces,
    grid: Rect,
    needle: Option<&str>,
    p: Palette,
) {
    let Some(sheet) = book.sheet() else { return };
    let high = M.grid_row as f32;
    let (first, last) = seen_columns(book, grid);
    let left = grid.x - sheet.scroll.0;
    let end = (left + sheet.column(sheet.columns()).0).min(grid.right());
    let side = M.grid_side as f32;
    for (number, y) in seen_rows(book, grid) {
        let below = Rect::new(grid.x, y + high - 1.0, end - grid.x, 1.0);
        round_fill(out, below, 0.0, FileDialog::selected(p));
        let Some(row) = sheet.row(number) else {
            continue;
        };
        // A text from further left may reach into sight.
        let from = row.cells.partition_point(|c| c.column < first);
        let from = from.saturating_sub(1);
        for (i, cell) in row.cells[from..].iter().enumerate() {
            if cell.column > last {
                break;
            }
            let (x, w) = sheet.column(cell.column);
            if w <= 0.0 {
                continue;
            }
            // A text goes on over empty cells beside it.
            let next = row.cells.get(from + i + 1);
            let until = next.map_or(sheet.column(sheet.columns()).0, |n| {
                sheet.column(n.column).0
            });
            let room = if cell.right { w } else { until - x };
            let area = Rect::new(left + x, y, room, high);
            if area.right() < grid.x {
                continue;
            }
            if needle.is_some_and(|n| crate::find::places(&cell.text, n).next().is_some()) {
                let own = Rect::new(area.x, y, w, high - 1.0);
                round_fill(out, own, 0.0, Preview::mark(p));
            }
            text(out, faces, cell, area, side, p);
        }
    }
    // Lines between the columns, but not through texts that go on.
    for column in first..=last.min(sheet.columns().saturating_sub(1)) {
        let (x, w) = sheet.column(column);
        let x = left + x + w - 1.0;
        for (number, y) in seen_rows(book, grid) {
            let through = sheet.row(number).is_some_and(|row| {
                let next = row.cells.partition_point(|c| c.column <= column);
                let after = row.cells.get(next).map(|c| c.column);
                let own = next.checked_sub(1).map(|i| &row.cells[i]);
                own.is_some_and(|c| {
                    let start = sheet.column(c.column).0;
                    let face = if c.strong { Face::Strong } else { Face::Body };
                    after != Some(column + 1)
                        && !c.right
                        && left + start + side + faces.width(face, c.shown(), M.grid_text) > x
                })
            });
            if !through && x >= grid.x {
                round_fill(out, Rect::new(x, y, 1.0, high), 0.0, FileDialog::fill(p));
            }
        }
    }
    if let Some((a, b)) = sheet.chosen() {
        let (x, _) = sheet.column(a.0);
        let (far, w) = sheet.column(b.0);
        let top = grid.y + sheet.line(a.1) as f32 * high - sheet.scroll.1;
        let low = grid.y + (sheet.line(b.1) + 1) as f32 * high - sheet.scroll.1;
        let (x, end) = (left + x, left + far + w);
        // Only what is in sight, and a little more so that no false edge is.
        let (x, end) = (x.max(-9.0), end.min(grid.right() + 9.0));
        let (top, low) = (top.max(-9.0), low.min(grid.bottom() + 9.0));
        if end > x && low > top {
            let r = Rect::new(x, top - 1.0, end - x, low - top);
            if a != b {
                round_fill(out, r, 0.0, Preview::mark(p));
            }
            if let Some(edge) = rounded(r.x, r.y, r.w, r.h, 2.0) {
                stroke(out, &edge, p.accent, 2.0);
            }
        }
    }
}

fn text(out: &mut PixmapMut, faces: &mut Faces, cell: &Cell, r: Rect, side: f32, p: Palette) {
    let face = if cell.strong {
        Face::Strong
    } else {
        Face::Body
    };
    let one;
    let text = cell.shown();
    let said = match text.contains('\n') {
        true => {
            one = text.replace('\n', " ");
            &one
        }
        false => text,
    };
    let said = cut(faces, face, said, M.grid_text, r.w - 2.0 * side + 0.5);
    let w = faces.width(face, &said, M.grid_text);
    let x = match cell.right {
        true => r.right() - side - w,
        false => r.x + side,
    };
    let y = baseline(faces, r.middle(), M.grid_text);
    faces.draw(out, face, &said, M.grid_text, x, y, p.text);
}
