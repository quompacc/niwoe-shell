use super::*;
use crate::bar::Item;
use crate::office::{Opened, What};

const PLAIN: Mods = Mods {
    ctrl: false,
    shift: false,
    alt: false,
};

fn cell(column: u32, text: &str) -> Cell {
    Cell {
        column,
        text: text.into(),
        right: text.parse::<f32>().is_ok(),
        strong: false,
    }
}

fn sheet(name: &str, rows: &[(u32, &[(u32, &str)])]) -> Sheet {
    let mut out = Sheet {
        name: name.into(),
        ..Sheet::default()
    };
    for (number, cells) in rows {
        out.rows.push(Row {
            number: *number,
            cells: cells.iter().map(|(c, t)| cell(*c, t)).collect(),
        });
    }
    out
}

/// A table with a hidden third row, and a long one.
pub fn app() -> App {
    let mut first = sheet(
        "Kosten",
        &[
            (3, &[(0, "Summe"), (2, "30")]),
            (0, &[(0, "Teil"), (1, "Anzahl"), (2, "Preis")]),
            (1, &[(0, "Böden"), (1, "4"), (2, "12")]),
            (2, &[(0, "Halter"), (2, "18")]),
        ],
    );
    first.hidden = vec![2];
    first.put_in_order();
    let mut long = sheet("Lang", &[]);
    long.rows = (0..500)
        .map(|n| Row {
            number: n,
            cells: (0..40).map(|c| cell(c, &format!("{n}"))).collect(),
        })
        .collect();
    let book = Book {
        sheets: vec![first, long],
        ..Book::default()
    };
    let faces = crate::faces::Faces::load("Inter 11").unwrap();
    let mut app = App::new(Some("/nirgends/Kosten.xlsx".into()), faces);
    app.resize(M.width as f32, M.height as f32);
    app.opened_office(Ok(Opened {
        what: What::Book(book),
        stamp: None,
    }));
    app
}

fn sheet_of(app: &App) -> &Sheet {
    app.book.as_ref().unwrap().sheet().unwrap()
}

fn ctrl(app: &mut App, key: Key) -> Action {
    app.key(
        key,
        Mods {
            ctrl: true,
            ..PLAIN
        },
        "",
    )
}

#[test]
fn rows_out_of_order_and_hidden_ones_are_put_right() {
    let app = app();
    let sheet = sheet_of(&app);
    let numbers: Vec<u32> = sheet.rows.iter().map(|r| r.number).collect();
    assert_eq!(numbers, [0, 1, 3]);
    assert_eq!(sheet.lines(), 3);
    assert_eq!([0, 1, 2, 3].map(|l| sheet.number(l)), [0, 1, 3, 4]);
    assert_eq!([0, 1, 3, 4].map(|n| sheet.line(n)), [0, 1, 2, 3]);
    assert_eq!(
        ["A", "Z", "AA", "XFD"],
        [0, 25, 26, 16_383].map(letters)[..]
    );
}

#[test]
fn cells_are_chosen_and_copied_for_other_tables() {
    let mut app = app();
    let grid = app.grid();
    let (x, y) = (f64::from(grid.x) + 5.0, f64::from(grid.y) + 5.0);
    app.press(x, y, 0, PLAIN);
    app.release(x, y);
    assert_eq!(sheet_of(&app).picked, Some(((0, 0), (0, 0))));
    assert_eq!(ctrl(&mut app, Key::Char('c')), Action::Copy("Teil".into()));
    app.key(
        Key::Down,
        Mods {
            shift: true,
            ..PLAIN
        },
        "",
    );
    app.key(
        Key::Down,
        Mods {
            shift: true,
            ..PLAIN
        },
        "",
    );
    app.key(
        Key::Right,
        Mods {
            shift: true,
            ..PLAIN
        },
        "",
    );
    let text = "Teil\tAnzahl\nBöden\t4\nSumme";
    assert_eq!(ctrl(&mut app, Key::Char('c')), Action::Copy(text.into()));
    ctrl(&mut app, Key::Char('a'));
    let text = "Teil\tAnzahl\tPreis\nBöden\t4\t12\nSumme\t\t30";
    assert_eq!(ctrl(&mut app, Key::Char('c')), Action::Copy(text.into()));
    // A head chooses its column, a drag from cell to cell.
    app.press(x, y - 26.0, 1000, PLAIN);
    app.release(x, y - 26.0);
    assert_eq!(app.copied_cells(), "Teil\nBöden\nSumme");
    app.press(x, y, 2000, PLAIN);
    app.moved(x + 100.0, y + 30.0);
    app.release(x + 100.0, y + 30.0);
    assert_eq!(sheet_of(&app).picked, Some(((0, 0), (1, 1))));
    assert_eq!(app.key(Key::Escape, PLAIN, ""), Action::Redraw);
    assert_eq!(app.key(Key::Escape, PLAIN, ""), Action::Close);
}

#[test]
fn nothing_can_be_changed() {
    let mut app = app();
    app.key(Key::Char('x'), PLAIN, "x");
    ctrl(&mut app, Key::Char('x'));
    ctrl(&mut app, Key::Char('z'));
    app.pasted("neu");
    assert!(!app.dirty() && !app.writable());
    assert_eq!(ctrl(&mut app, Key::Char('s')), Action::None);
    assert!(app.writes().is_none());
}

#[test]
fn a_long_sheet_scrolls_and_the_keys_stay_in_it() {
    let mut app = app();
    let tab = app.tabs().unwrap().tabs[1].1;
    let (x, y) = (f64::from(tab.x) + 5.0, f64::from(tab.middle()));
    app.moved(x, y);
    assert_eq!(app.hover, Some(Item::Tab(1)));
    app.press(x, y, 0, PLAIN);
    app.release(x, y);
    assert_eq!(app.book.as_ref().unwrap().at, 1);
    assert!(app.depth() > 10_000.0 && app.thumb().is_some());
    ctrl(&mut app, Key::End);
    assert_eq!(sheet_of(&app).picked, Some(((39, 499), (39, 499))));
    let grid = app.grid();
    let seen = app.place_at(
        f64::from(grid.right()) - 3.0,
        f64::from(grid.bottom()) - 3.0,
    );
    assert_eq!(seen, Some((39, 499)));
    ctrl(&mut app, Key::Home);
    assert_eq!(sheet_of(&app).scroll, (0.0, 0.0));
    assert!(app.scrolled(false, 100.0) && app.scrolled(true, 50.0));
    assert_eq!(sheet_of(&app).scroll, (50.0, 100.0));
    ctrl(&mut app, Key::PageUp);
    assert_eq!(app.book.as_ref().unwrap().at, 0);
}

#[test]
fn searching_goes_from_cell_to_cell() {
    let mut app = app();
    ctrl(&mut app, Key::Char('f'));
    for c in "e".chars() {
        app.key(Key::Char(c), PLAIN, &c.to_string());
    }
    assert_eq!(app.search.as_ref().unwrap().found.len(), 4);
    let mut seen = vec![sheet_of(&app).picked.unwrap().1];
    for _ in 0..3 {
        app.key(Key::Enter, PLAIN, "\r");
        seen.push(sheet_of(&app).picked.unwrap().1);
    }
    assert_eq!(seen, [(0, 0), (2, 0), (0, 1), (0, 3)]);
    assert!(app.copied_cells() == "Summe");
}

#[test]
fn an_empty_book_does_no_harm() {
    let mut app = app();
    app.opened_office(Ok(Opened {
        what: What::Book(Book {
            sheets: vec![Sheet::default()],
            ..Book::default()
        }),
        stamp: None,
    }));
    app.press(100.0, 200.0, 0, PLAIN);
    app.moved(300.0, 300.0);
    app.release(300.0, 300.0);
    for key in [Key::Down, Key::End, Key::PageDown, Key::Space] {
        app.key(key, PLAIN, "");
        ctrl(&mut app, key);
    }
    ctrl(&mut app, Key::Char('a'));
    ctrl(&mut app, Key::Char('f'));
    app.scrolled(false, 100.0);
}
