//! The tables of an Excel file: the values it kept when it was saved, in
//! the patterns it gives them. Nothing is computed here.

use std::collections::HashMap;
use std::sync::Arc;

use super::xml::{nodes, Node, Tag};
use super::{format, relations, Parts, MOST_CELLS};
use crate::book::{Book, Cell, Row, Sheet};

/// Longer patterns for numbers are not read; Excel itself stops at 255.
const LONGEST: usize = 1024;
const MAIN: &str = "xl/workbook.xml";
/// The last column and row Excel knows.
const COLUMNS: u32 = 16_384;
const ROWS: u32 = 1_048_576;
/// Pixels of a digit of the usual face, and beside a text.
const DIGIT: f32 = 7.4;
const BESIDE: f32 = 6.0;

#[derive(Default)]
struct Look {
    /// Shared: one pattern may serve every cell.
    code: Arc<str>,
    strong: bool,
}

pub fn read(parts: &Parts) -> Option<Book> {
    let main = parts.get(MAIN)?;
    let relations = relations(parts, MAIN);
    let texts = parts.get("xl/sharedStrings.xml");
    let texts = texts.map_or_else(Vec::new, |x| shared(x));
    let looks = parts.get("xl/styles.xml");
    let looks = looks.map_or_else(Vec::new, |x| looks_of(x));
    let mut late = false;
    let mut book = Book::default();
    let mut left = MOST_CELLS;
    for node in nodes(main) {
        let Node::Open(tag) = node else { continue };
        match tag.name {
            "workbookPr" => late = matches!(tag.get("date1904").as_deref(), Some("1" | "true")),
            "sheet" => {
                if tag.get("state").is_some_and(|s| s != "visible") {
                    continue;
                }
                let part = tag.get("id").and_then(|id| relations.get(&*id));
                // One with nothing but a chart has no part here.
                let Some(xml) = part.and_then(|p| parts.get(&p.0)) else {
                    continue;
                };
                let name = tag.get("name").unwrap_or_default().into_owned();
                let mut sheet = sheet(xml, &texts, &looks, late, &mut left);
                sheet.name = name;
                book.sheets.push(sheet);
            }
            _ => {}
        }
    }
    book.cut = left == 0;
    (!book.sheets.is_empty()).then_some(book)
}

/// The texts cells name by number.
fn shared(xml: &str) -> Vec<Arc<str>> {
    let mut out = Vec::new();
    let mut text = String::new();
    let mut all = nodes(xml);
    while let Some(node) = all.next() {
        match node {
            Node::Open(tag) if tag.name == "t" => text.push_str(&all.text()),
            // How a word is spoken, in Japanese.
            Node::Open(tag) if tag.name == "rPh" => all.leave(),
            Node::Close("si") => out.push(std::mem::take(&mut text).into()),
            _ => {}
        }
    }
    out
}

fn looks_of(xml: &str) -> Vec<Look> {
    let mut codes: HashMap<u32, Arc<str>> = HashMap::new();
    let mut fonts: Vec<bool> = Vec::new();
    let mut out = Vec::new();
    let mut within = "";
    for node in nodes(xml) {
        let tag = match node {
            Node::Open(tag) => tag,
            Node::Close("fonts" | "cellXfs") => {
                within = "";
                continue;
            }
            _ => continue,
        };
        match (within, tag.name) {
            (_, "numFmt") => {
                if let (Some(id), Some(code)) = (tag.number("numFmtId"), tag.get("formatCode")) {
                    if code.len() <= LONGEST {
                        codes.insert(id, code.as_ref().into());
                    }
                }
            }
            (_, "fonts") => within = "fonts",
            (_, "cellXfs") => within = "cells",
            ("fonts", "font") => fonts.push(false),
            ("fonts", "b") => {
                if let Some(font) = fonts.last_mut() {
                    *font = tag.on();
                }
            }
            ("cells", "xf") => {
                let id: u32 = tag.number("numFmtId").unwrap_or(0);
                let font: usize = tag.number("fontId").unwrap_or(0);
                out.push(Look {
                    code: match codes.get(&id) {
                        Some(code) => code.clone(),
                        None => format::built_in(id).into(),
                    },
                    strong: fonts.get(font).copied().unwrap_or(false),
                });
            }
            _ => {}
        }
    }
    out
}

/// `AB12`: its column and row, from nought.
fn place(name: &str) -> Option<(u32, u32)> {
    let cut = name.find(|c: char| c.is_ascii_digit())?;
    let column = name[..cut].bytes().try_fold(0u32, |sum, b| {
        let digit = b
            .to_ascii_uppercase()
            .checked_sub(b'A')
            .filter(|d| *d < 26)?;
        Some((sum * 26 + u32::from(digit) + 1).min(COLUMNS + 1))
    })?;
    let row: u32 = name[cut..].parse().ok()?;
    let there = (1..=COLUMNS).contains(&column) && (1..=ROWS).contains(&row);
    there.then(|| (column - 1, row - 1))
}

fn sheet(xml: &str, texts: &[Arc<str>], looks: &[Look], late: bool, left: &mut usize) -> Sheet {
    let mut out = Sheet::default();
    let mut row = Row::default();
    // Rows and cells may leave out where they are: then they follow on.
    let (mut next_row, mut next_column) = (0, 0);
    let mut cell: Option<(u32, String, usize)> = None;
    let (mut value, mut formula) = (String::new(), String::new());
    let mut all = nodes(xml);
    while let Some(node) = all.next() {
        match node {
            Node::Open(tag) => match tag.name {
                "col" => column(&mut out, &tag),
                "sheetFormatPr" => {
                    out.usual = tag.number("defaultColWidth").map(wide);
                }
                "row" => {
                    let number = tag.number::<u32>("r").and_then(|r| r.checked_sub(1));
                    let number = number.unwrap_or(next_row).min(ROWS - 1);
                    (next_row, next_column) = (number + 1, 0);
                    row = Row {
                        number,
                        cells: Vec::new(),
                    };
                    if matches!(tag.get("hidden").as_deref(), Some("1" | "true")) {
                        out.hidden.push(number);
                    }
                }
                "c" => {
                    let at = tag.get("r").and_then(|r| place(&r));
                    let at = at.map_or(next_column, |p| p.0);
                    next_column = at + 1;
                    let kind = tag.get("t").unwrap_or_default().into_owned();
                    cell = Some((at, kind, tag.number("s").unwrap_or(0)));
                    value.clear();
                    formula.clear();
                }
                "v" | "t" => value.push_str(&all.text()),
                "f" => formula = all.text(),
                "rPh" => all.leave(),
                _ => {}
            },
            Node::Close("c") => {
                let Some((column, kind, look)) = cell.take() else {
                    continue;
                };
                let look = looks.get(look);
                let made = shown(&kind, &value, look, texts, late);
                let (text, right) = match made {
                    // Never computed by the program that wrote it.
                    None if !formula.is_empty() => (format!("={formula}").into(), false),
                    None => continue,
                    Some(made) => made,
                };
                if text.is_empty() || *left == 0 {
                    continue;
                }
                *left -= 1;
                row.cells.push(Cell {
                    column,
                    text,
                    right,
                    strong: look.is_some_and(|l| l.strong),
                });
            }
            Node::Close("row") if !row.cells.is_empty() => {
                out.rows.push(std::mem::take(&mut row));
            }
            Node::Close("sheetData") if *left == 0 => break,
            _ => {}
        }
    }
    out.put_in_order();
    out
}

/// Pixels of a column as wide as so many digits.
fn wide(digits: f32) -> f32 {
    digits.clamp(0.0, 255.0) * DIGIT + 2.0 * BESIDE
}

fn column(sheet: &mut Sheet, tag: &Tag) {
    let (Some(from), Some(to)) = (tag.number::<u32>("min"), tag.number::<u32>("max")) else {
        return;
    };
    let hidden = matches!(tag.get("hidden").as_deref(), Some("1" | "true"));
    let width = match tag.number::<f32>("width") {
        _ if hidden => 0.0,
        Some(digits) => wide(digits),
        None => return,
    };
    if from >= 1 && from <= to && from <= COLUMNS {
        sheet.widths.push((from - 1..to.min(COLUMNS), width));
    }
}

/// What stands in a cell, and whether it is a number: those stand at the
/// right.
fn shown(
    kind: &str,
    value: &str,
    look: Option<&Look>,
    texts: &[Arc<str>],
    late: bool,
) -> Option<(Arc<str>, bool)> {
    if value.is_empty() {
        return None;
    }
    Some(match kind {
        "s" => {
            let text = texts.get(value.trim().parse::<usize>().ok()?)?;
            (Arc::clone(text), false)
        }
        "str" | "inlineStr" | "e" => (value.into(), false),
        "b" => (super::truth(value.trim() == "1").into(), false),
        "d" => (value.replace('T', " ").into(), true),
        _ => match value.trim().parse::<f64>() {
            Ok(number) => {
                let code = look.map_or("", |l| &*l.code);
                (format::shown(number, code, late).into(), true)
            }
            Err(_) => (value.into(), false),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_are_named_by_letters_and_a_number() {
        assert_eq!(place("A1"), Some((0, 0)));
        assert_eq!(place("AB12"), Some((27, 11)));
        assert_eq!(place("XFD1048576"), Some((16_383, 1_048_575)));
        for odd in ["", "A", "1", "A0", "XFE1", "ZZZZZZZZ1", "A9999999999", "Ä1"] {
            assert_eq!(place(odd), None, "{odd}");
        }
    }
}
