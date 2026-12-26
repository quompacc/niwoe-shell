//! CSV: a table as a text. What separates the values is found out, since
//! the file does not say it: German programs write semicolons, others
//! commas or tabs. The values are shown as they stand there.

use super::MOST_CELLS;
use crate::book::{Book, Cell, Row, Sheet};

const SIGNS: [char; 4] = [';', '\t', ',', '|'];
/// So many lines tell which sign it is.
const TRIED: usize = 20;

pub fn read(text: &str) -> Book {
    let (sign, text) = sign(text);
    let mut sheet = Sheet::default();
    let mut left = MOST_CELLS;
    let mut cut = false;
    for (number, values) in (0..).zip(Lines { text, sign }) {
        if values.len() > left {
            cut = true;
            break;
        }
        left -= values.len();
        let cells = (0..).zip(values).filter(|(_, v)| !v.trim().is_empty());
        let cells = cells.map(|(column, value)| Cell {
            column,
            right: is_number(&value),
            text: value.into(),
            strong: false,
        });
        let cells: Vec<Cell> = cells.collect();
        if !cells.is_empty() {
            sheet.rows.push(Row { number, cells });
        }
    }
    name_columns(&mut sheet);
    Book {
        sheets: vec![sheet],
        cut,
        ..Book::default()
    }
}

/// Names over the columns: a first line without numbers, above others.
fn name_columns(sheet: &mut Sheet) {
    let [first, _, ..] = &mut sheet.rows[..] else {
        return;
    };
    if first.number == 0 && first.cells.iter().all(|c| !c.right) {
        first.cells.iter_mut().for_each(|c| c.strong = true);
    }
}

/// The separating sign, and the text after a line that names it.
fn sign(text: &str) -> (char, &str) {
    if let Some(rest) = text.strip_prefix("sep=") {
        let mut chars = rest.chars();
        if let Some(sign) = chars.next().filter(|c| SIGNS.contains(c)) {
            let rest = chars.as_str().trim_start_matches('\r');
            return (sign, rest.strip_prefix('\n').unwrap_or(rest));
        }
    }
    let worth = |sign: char| {
        let lines = Lines { text, sign };
        let counts: Vec<usize> = lines.take(TRIED).map(|l| l.len()).collect();
        let first = counts.first().copied().unwrap_or(0);
        let same = counts.iter().filter(|c| **c == first).count();
        // The sign that splits every line alike, then the one that does
        // it more often.
        (first > 1, same, first)
    };
    let mut best = SIGNS[0];
    for sign in &SIGNS[1..] {
        if worth(*sign) > worth(best) {
            best = *sign;
        }
    }
    (best, text)
}

/// The values line by line. In quotes, signs and line ends are text.
struct Lines<'a> {
    text: &'a str,
    sign: char,
}

impl Iterator for Lines<'_> {
    type Item = Vec<String>;

    fn next(&mut self) -> Option<Vec<String>> {
        if self.text.is_empty() {
            return None;
        }
        let mut values = Vec::new();
        let mut value = String::new();
        let mut quoted = false;
        let mut chars = self.text.char_indices().peekable();
        let mut end = self.text.len();
        while let Some((at, c)) = chars.next() {
            match c {
                '"' if quoted => {
                    if chars.next_if(|(_, c)| *c == '"').is_some() {
                        value.push('"');
                    } else {
                        quoted = false;
                    }
                }
                '"' if value.is_empty() => quoted = true,
                '\n' if !quoted => {
                    end = at + 1;
                    break;
                }
                '\r' if !quoted => {}
                c if c == self.sign && !quoted => {
                    values.push(std::mem::take(&mut value));
                    if values.len() > MOST_CELLS {
                        // More than is shown of all lines together.
                        end = self.text.len();
                        break;
                    }
                }
                c => value.push(c),
            }
        }
        values.push(value);
        self.text = &self.text[end..];
        Some(values)
    }
}

/// "1.234,50", "-3", "12 %", "4.99 €".
fn is_number(value: &str) -> bool {
    let value = value.trim().trim_matches(['€', '$', '%', ' ', '\u{a0}']);
    let value = value.strip_prefix(['-', '+']).unwrap_or(value);
    value.starts_with(|c: char| c.is_ascii_digit())
        && value
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '\'' | ' ' | '\u{a0}'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(text: &str) -> Vec<String> {
        let book = read(text);
        let rows = book.sheets[0].rows.iter();
        let row = |r: &Row| {
            let cells = r.cells.iter();
            let cells = cells.map(|c| format!("{}{}", crate::book::letters(c.column), c.text));
            format!("{} {}", r.number + 1, cells.collect::<Vec<_>>().join("|"))
        };
        rows.map(row).collect()
    }

    #[test]
    fn the_sign_is_found_out() {
        let german = "Teil;Preis\r\nBrett;4,50\r\nDübel;0,10\r\n";
        assert_eq!(
            told(german),
            ["1 ATeil|BPreis", "2 ABrett|B4,50", "3 ADübel|B0,10"]
        );
        assert_eq!(told("a,b,c\n1,2,3"), ["1 Aa|Bb|Cc", "2 A1|B2|C3"]);
        assert_eq!(told("a\tb, c\n1\t2")[0], "1 Aa|Bb, c");
        assert_eq!(told("sep=|\nx;y|z")[0], "1 Ax;y|Bz");
        assert_eq!(
            told("nur eine Spalte\nzwei"),
            ["1 Anur eine Spalte", "2 Azwei"]
        );
        assert!(told("").is_empty());
    }

    #[test]
    fn quotes_hold_signs_line_ends_and_quotes() {
        let text = "a;\"b;\n\"\"c\"\"\";d\n\n;;x\n\"offen;";
        assert_eq!(told(text), ["1 Aa|Bb;\n\"c\"|Cd", "3 Cx", "4 Aoffen;"]);
    }

    #[test]
    fn numbers_stand_right_and_names_are_strong() {
        let book = read("Datum;Summe\n24.12.2026;-1.234,50 €\nx-1;12 %");
        let rows = &book.sheets[0].rows;
        assert!(rows[0].cells.iter().all(|c| c.strong && !c.right));
        assert!(rows[1].cells[1].right && rows[2].cells[1].right);
        assert!(!rows[2].cells[0].right && !rows[1].cells[1].strong);
        assert!(!read("1;2\n3;4").sheets[0].rows[0].cells[0].strong);
        assert!(!read("a;b").sheets[0].rows[0].cells[0].strong);
    }
}
