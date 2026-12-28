use niwoe_scene::keys::{Key, Mods};
use niwoe_scene::window::Button;

use super::*;
use crate::app::tests::app as text_app;
use crate::bar::{self, Item};

const PLAIN: Mods = Mods {
    ctrl: false,
    shift: false,
    alt: false,
};
const CTRL: Mods = Mods {
    ctrl: true,
    ..PLAIN
};

/// Lines of words, each ten points wide per character and twelve high.
fn text(lines: &[&str]) -> Text {
    let mut out = Text::default();
    for (row, line) in lines.iter().enumerate() {
        let mut x = 50.0;
        let count = line.split(' ').count();
        for (i, said) in line.split(' ').enumerate() {
            if !out.plain.is_empty() {
                out.plain.push(' ');
            }
            let from = out.plain.len();
            out.plain.push_str(said);
            let y = 100.0 + row as f32 * 20.0;
            let right = x + said.chars().count() as f32 * 10.0;
            out.words.push(Word {
                from,
                to: out.plain.len(),
                x,
                y,
                right,
                low: y + 12.0,
                last: i + 1 == count,
            });
            x = right + 10.0;
        }
    }
    out
}

/// Three pages, the second lying; as wide as the window at a scale of one.
pub fn pdf() -> App {
    let mut app = text_app("Anleitung.pdf", "");
    app.resize(600.0, 800.0);
    app.opened(Ok(Opened {
        sizes: vec![(600.0, 850.0), (400.0, 300.0), (600.0, 850.0)],
        stamp: None,
    }));
    let first = text(&["Zwischen zwei Haltern", "höchstens 60 cm"]);
    app.told_texts(1, 0, vec![first]);
    let more = vec![text(&["Seite zwei"]), text(&["Halter am Ende"])];
    app.told_texts(1, 1, more);
    app
}

fn drag(app: &mut App, a: (f64, f64), b: (f64, f64)) {
    app.moved(a.0, a.1);
    app.press(a.0, a.1, 10_000, PLAIN);
    app.moved(b.0, b.1);
    app.release(b.0, b.1);
}

#[test]
fn pages_lie_beneath_each_other_and_narrow_ones_in_the_middle() {
    let mut app = pdf();
    let sheets = app.sheets.as_ref().unwrap();
    assert_eq!(sheets.area(0), Rect::new(0.0, 0.0, 600.0, 850.0));
    assert_eq!(sheets.area(1), Rect::new(100.0, 860.0, 400.0, 300.0));
    assert_eq!(sheets.height, 860.0 + 310.0 + 850.0);
    assert_eq!(app.leaves(), Some((1, 3)));
    assert_eq!(app.depth(), 2020.0 - 800.0);
    app.scroll_to(1e9);
    assert_eq!(app.leaves(), Some((3, 3)));
}

#[test]
fn one_wide_page_does_not_make_the_others_small() {
    let mut app = pdf();
    let mut sizes = vec![(600.0, 850.0); 3];
    sizes.push((1200.0, 600.0));
    app.opened(Ok(Opened { sizes, stamp: None }));
    let sheets = app.sheets.as_ref().unwrap();
    assert_eq!(sheets.area(0).w, 600.0);
    assert_eq!((sheets.area(3).w, sheets.area(3).h), (600.0, 300.0));
    assert_eq!(sheets.reach(), 0.0);
}

#[test]
fn a_selection_is_copied_with_its_lines_and_offered() {
    let mut app = pdf();
    // From within "zwei" to the end of "60" in the next line.
    drag(&mut app, (161.0, 106.0), (170.0, 126.0));
    assert_eq!(app.picked_text(), "ei Haltern\nhöchstens 60");
    let offer = {
        let _scale = app.scaled();
        bar::offer(&app).unwrap()
    };
    assert!(offer.area.y >= 132.0);
    let copy = offer.items[0].1;
    let (x, y) = (f64::from(copy.x + 5.0), f64::from(copy.middle()));
    app.moved(x, y);
    assert_eq!(app.hover, Some(Item::Copy));
    app.press(x, y, 20_000, PLAIN);
    let copied = Action::Copy("ei Haltern\nhöchstens 60".into());
    assert_eq!(app.release(x, y), copied);
    assert!(!app.sheets.as_ref().unwrap().offered);
}

#[test]
fn a_selection_goes_over_pages() {
    let mut app = pdf();
    app.key(Key::Char('a'), CTRL, "");
    let all = "Zwischen zwei Haltern\nhöchstens 60 cm\nSeite zwei\nHalter am Ende";
    assert_eq!(app.picked_text(), all);
    let sheets = app.sheets.as_ref().unwrap();
    let (from, to) = sheets.selection();
    assert_eq!(sheets.marks(0, from, to).len(), 2);
    assert_eq!(sheets.marks(1, from, to).len(), 1);
}

#[test]
fn double_and_triple_clicks_take_a_word_and_a_line() {
    let sheets = pdf().sheets.unwrap();
    let said = |(a, b): (Pos, Pos)| sheets.plain[a.line][a.at..b.at].to_owned();
    assert_eq!(said(sheets.around(75.0, 126.0, false)), "höchstens");
    assert_eq!(said(sheets.around(75.0, 126.0, true)), "höchstens 60 cm");
    assert_eq!(
        said(sheets.around(75.0, 106.0, true)),
        "Zwischen zwei Haltern"
    );
}

#[test]
fn searching_goes_through_all_pages() {
    let mut app = pdf();
    app.key(Key::Char('f'), CTRL, "");
    for c in "halter".chars() {
        app.key(Key::Char(c), PLAIN, &c.to_string());
    }
    assert_eq!(app.search.as_ref().unwrap().found.len(), 2);
    assert_eq!(app.down(), 0.0);
    app.key(Key::Enter, PLAIN, "");
    assert_eq!(app.leaves(), Some((3, 3)));
    // A line end on the page is no hindrance.
    let search = app.search.as_mut().unwrap();
    search.field.set("haltern höchstens");
    app.look_up();
    assert_eq!(app.search.as_ref().unwrap().found.len(), 1);
}

#[test]
fn a_place_found_only_later_is_shown_then() {
    let mut app = pdf();
    let mut later = Vec::new();
    std::mem::swap(&mut later, &mut app.sheets.as_mut().unwrap().plain);
    let words = std::mem::take(&mut app.sheets.as_mut().unwrap().words);
    app.key(Key::Char('f'), CTRL, "");
    app.search.as_mut().unwrap().field.set("ende");
    app.look_up();
    let texts = later.into_iter().zip(words);
    let texts = texts.map(|(plain, words)| Text { plain, words });
    app.told_texts(1, 0, texts.collect());
    assert_eq!(app.leaves(), Some((3, 3)));
}

#[test]
fn enlarging_keeps_the_place_and_steps_back_end_where_they_began() {
    let mut app = pdf();
    app.scroll_to(400.0);
    app.key(Key::Char('+'), CTRL, "");
    let sheets = app.sheets.as_ref().unwrap();
    assert!((sheets.zoom - 1.2).abs() < 1e-6);
    // The middle of the window was at 800 of 850.
    assert!((sheets.scroll.1 + 400.0 - 800.0 * 1.2).abs() < 2.0);
    assert_eq!(sheets.reach(), 120.0);
    assert_eq!(sheets.scroll.0, 60.0);
    app.key(Key::Char('-'), CTRL, "");
    assert_eq!(app.sheets.as_ref().unwrap().zoom, 1.0);
    assert!((app.down() - 400.0).abs() < 2.0);
    for _ in 0..40 {
        app.key(Key::Char('+'), CTRL, "");
    }
    assert_eq!(app.sheets.as_ref().unwrap().zoom, M.zoom_most);
    app.key(Key::Char('0'), CTRL, "");
    assert_eq!(app.sheets.as_ref().unwrap().zoom, 1.0);
}

#[test]
fn pages_in_sight_are_drawn_first_and_one_at_a_time() {
    let mut app = pdf();
    let first = app.wanted_sheet().unwrap();
    assert_eq!((first.page, first.dots), (0, 1.0));
    assert_eq!(app.wanted_sheet(), None);
    app.drawn(first, Pixmap::new(6, 8));
    let second = app.wanted_sheet().unwrap();
    assert_eq!(second.page, 1);
    // One that cannot be drawn is not asked for again and again.
    app.drawn(second, None);
    assert_eq!(app.wanted_sheet(), None);
    app.scroll_to(1e9);
    assert_eq!(app.wanted_sheet().unwrap().page, 2);
}

#[test]
fn a_new_version_of_the_file_stays_at_its_place() {
    let mut app = pdf();
    app.scroll_to(900.0);
    let old = app.wanted_sheet().unwrap();
    let sizes = vec![(600.0, 850.0); 4];
    app.opened(Ok(Opened { sizes, stamp: None }));
    assert_eq!((app.down(), app.leaves()), (900.0, Some((2, 4))));
    app.drawn(old, Pixmap::new(6, 8));
    app.told_texts(1, 0, vec![Text::default()]);
    assert!(app.sheets.as_ref().unwrap().plain.is_empty());
    assert!(app.wanted_sheet().is_some());
}

#[test]
fn nothing_of_a_pdf_is_written() {
    let mut app = pdf();
    assert_eq!(app.key(Key::Char('s'), CTRL, ""), Action::None);
    app.key(Key::Char('x'), PLAIN, "x");
    app.pasted("fremd");
    assert!(!app.dirty() && app.writes().is_none());
    assert_eq!(app.key(Key::Char('p'), CTRL, ""), Action::Print);
    assert_eq!(app.key(Key::Char('w'), CTRL, ""), Action::Close);
}

#[test]
fn the_bar_fits_a_narrow_window() {
    let mut app = pdf();
    let _scale = app.scaled();
    assert!(bar::layout(&app).of(Item::Pages).is_some());
    app.key(Key::Char('f'), CTRL, "");
    app.resize(M.min_width as f32, 400.0);
    let bar = bar::layout(&app);
    assert!(bar.of(Item::Frame(Button::Close)).is_some() && bar.of(Item::Field).is_some());
    assert!(bar.name.w > 0.0);
}
