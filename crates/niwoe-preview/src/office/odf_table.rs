//! The tables of LibreOffice (ODS): every value stands there as it is
//! shown, too.

use std::sync::Arc;

use super::odf_style::Styles;
use super::xml::{nodes, Node, Nodes};
use super::{format, Parts, MOST_CELLS};
use crate::book::{Book, Cell, Row, Sheet};

const COLUMNS: u32 = 16_384;
const ROWS: u32 = 1_048_576;
/// The same cell or row again: this often at most.
const AGAIN: u32 = 1024;

pub fn read(parts: &Parts) -> Option<Book> {
    let xml = parts.get("content.xml")?;
    let styles = Styles::read(parts);
    let mut book = Book::default();
    let mut left = MOST_CELLS;
    let mut all = nodes(xml);
    all.find(|n| matches!(n, Node::Open(t) if t.name == "spreadsheet"))?;
    while let Some(node) = all.next() {
        match node {
            Node::Open(tag) if tag.name == "table" => {
                let mut sheet = sheet(&mut all, &styles, &mut left);
                sheet.name = tag.get("name").unwrap_or_default().into_owned();
                book.sheets.push(sheet);
            }
            // Changes that were made, and what a chart is made of.
            Node::Open(tag) if matches!(tag.name, "tracked-changes" | "dde-links") => all.leave(),
            Node::Close("spreadsheet") => break,
            _ => {}
        }
    }
    book.cut = left == 0;
    (!book.sheets.is_empty()).then_some(book)
}

fn sheet(all: &mut Nodes, styles: &Styles, left: &mut usize) -> Sheet {
    let mut out = Sheet::default();
    let (mut row, mut column) = (0u32, 0u32);
    let mut columns = 0u32;
    let mut cells: Vec<Cell> = Vec::new();
    let mut row_again = 1;
    while let Some(node) = all.next() {
        match node {
            Node::Open(tag) => {
                let hidden = tag
                    .get("visibility")
                    .is_some_and(|v| matches!(&*v, "collapse" | "filter"));
                let again = |name| tag.number::<u32>(name).unwrap_or(1).max(1);
                match tag.name {
                    "table-column" => {
                        let to = columns.saturating_add(again("number-columns-repeated"));
                        let to = to.min(COLUMNS);
                        let name = tag.get("style-name").unwrap_or_default();
                        let width = styles.find("table-column", &name, |s| s.width);
                        let width = if hidden { Some(0.0) } else { width };
                        if let Some(width) = width {
                            out.widths.push((columns..to, width));
                        }
                        columns = to;
                    }
                    "table-row" => {
                        column = 0;
                        cells.clear();
                        row_again = again("number-rows-repeated");
                        if hidden {
                            let to = row.saturating_add(row_again.min(ROWS)).min(ROWS);
                            out.hidden.extend(row..to);
                        }
                    }
                    "table-cell" | "covered-table-cell" => {
                        let times = again("number-columns-repeated");
                        let kind = tag.get("value-type").unwrap_or_default().into_owned();
                        let name = tag.get("style-name").unwrap_or_default().into_owned();
                        let strong = styles.find("table-cell", &name, |s| s.strong);
                        let said = said(all);
                        let text = match (said.is_empty(), tag.get("value")) {
                            (true, Some(value)) => format::bare(&value),
                            _ => said,
                        };
                        if !text.is_empty() {
                            let text: Arc<str> = text.into();
                            for i in 0..times.min(AGAIN) {
                                if *left == 0 || column + i >= COLUMNS {
                                    break;
                                }
                                *left -= 1;
                                cells.push(Cell {
                                    column: column + i,
                                    text: Arc::clone(&text),
                                    right: !matches!(&*kind, "" | "string" | "boolean"),
                                    strong: strong.unwrap_or(false),
                                });
                            }
                        }
                        column = column.saturating_add(times).min(COLUMNS);
                    }
                    // Pictures and charts that lie over the cells.
                    "shapes" | "forms" | "named-expressions" => all.leave(),
                    _ => {}
                }
            }
            Node::Close("table-row") => {
                let own = std::mem::take(&mut cells);
                if !own.is_empty() {
                    for i in 0..row_again.min(AGAIN) {
                        if row + i >= ROWS || (i > 0 && *left < own.len()) {
                            break;
                        }
                        *left -= if i > 0 { own.len() } else { 0 };
                        out.rows.push(Row {
                            number: row + i,
                            cells: own.clone(),
                        });
                    }
                }
                row = row.saturating_add(row_again).min(ROWS);
            }
            Node::Close("table") => break,
            _ => {}
        }
    }
    out.put_in_order();
    out
}

/// The text of the cell that was just opened, its paragraphs as lines.
fn said(all: &mut Nodes) -> String {
    let (mut deep, mut out, mut lines) = (1, String::new(), 0);
    while deep > 0 {
        match all.next() {
            Some(Node::Open(tag)) => match tag.name {
                "annotation" | "shapes" | "frame" => all.leave(),
                name => {
                    deep += 1;
                    match name {
                        "p" => {
                            lines += 1;
                            if lines > 1 {
                                out.push('\n');
                            }
                        }
                        "s" => {
                            let blanks = tag.number("c").unwrap_or(1usize).min(64);
                            out.extend(std::iter::repeat_n(' ', blanks));
                        }
                        _ => {}
                    }
                }
            },
            Some(Node::Close(_)) => deep -= 1,
            Some(Node::Text(text)) if lines > 0 => out.push_str(&text),
            Some(Node::Text(_)) => {}
            None => break,
        }
    }
    out
}
