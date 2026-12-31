//! Looking for mails, with made-up ones.

use niwoe_mail::desk::Lines;
use niwoe_mail::post::{News, Query};
use niwoe_mail::store::ListScope;
use niwoe_mail::sync::Changes;
use niwoe_scene::keys::{Key, Mods};

use super::app::{App, Target, M};
use super::mails::Want;
use super::search::Further;
use super::tests::{click, enter, write};
use super::tests_mails::{lines, reading};

const HERE: ListScope = ListScope::Folder(1);

fn query(text: &str) -> Query {
    Query {
        text: text.into(),
        scope: HERE,
    }
}

fn ctrl_f(app: &mut App) {
    let mods = Mods {
        ctrl: true,
        ..Mods::default()
    };
    app.key(Key::Char('f'), mods, "");
}

/// "rechnung" was typed and some were found.
pub fn found() -> App {
    let mut app = reading(&["erika@gmx.de"]);
    ctrl_f(&mut app);
    write(&mut app, "rechnung");
    app.wants();
    let mut got = lines(HERE, 0..4, false);
    got.lines[2].folder = 6;
    app.heard(News::Found(query("rechnung"), got));
    app
}

fn none() -> Lines {
    lines(HERE, 0..0, false)
}

#[test]
fn what_is_typed_is_looked_for_at_once() {
    let mut app = reading(&["erika@gmx.de"]);
    app.wants();
    click(&mut app, Target::Search);
    assert_eq!(app.wants(), []);
    write(&mut app, "re");
    let find = |text| Want::Find(query(text), vec![], 100);
    assert_eq!(app.wants(), [find("r"), find("re")]);
    // The folder's own list and an answer to less than that come late.
    app.heard(News::Lines(lines(HERE, 0..9, false)));
    app.heard(News::Found(query("r"), lines(HERE, 0..5, false)));
    assert_eq!(app.mails.lines.len(), 30);
    app.heard(News::Found(query("re"), lines(HERE, 0..2, false)));
    assert_eq!(app.mails.lines.len(), 2);
    // A space more looks for nothing else, but new mail may fit.
    app.heard(News::Changed(Changes {
        folders: vec![3],
        ..Changes::default()
    }));
    assert_eq!(app.wants(), [find("re")]);
    // First the text goes, with it the search, then the keyboard.
    app.key(Key::Escape, Mods::default(), "");
    assert_eq!(app.wants(), [Want::List(HERE, 100)]);
    assert!(app.mails.search.on);
    app.key(Key::Escape, Mods::default(), "");
    assert!(!app.mails.search.on);
}

#[test]
fn the_providers_are_asked_only_when_the_user_says_so() {
    let mut app = found();
    assert_eq!(app.wants(), []);
    click(&mut app, Target::Further);
    assert_eq!(app.wants(), [Want::Further(query("rechnung"))]);
    // Once is enough.
    ctrl_f(&mut app);
    enter(&mut app);
    assert_eq!(app.wants(), []);
    app.heard(News::Further(query("rechnun"), vec![1], true));
    assert_eq!(app.mails.search.further, Further::Waits);
    app.heard(News::Further(query("rechnung"), vec![77], false));
    assert_eq!(app.wants(), [Want::Find(query("rechnung"), vec![77], 100)]);
    enter(&mut app);
    assert_eq!(app.wants(), [Want::Further(query("rechnung"))]);
    app.heard(News::Further(query("rechnung"), vec![77], true));
    assert!(!app.mails.goes_further());
    app.wants();
    // Another word knows nothing of that.
    ctrl_f(&mut app);
    write(&mut app, "x");
    assert_eq!(app.wants(), [Want::Find(query("x"), vec![], 100)]);
    assert_eq!(app.mails.search.further, Further::No);
}

#[test]
fn a_found_mail_opens_and_a_folder_ends_the_search() {
    let mut app = found();
    app.key(Key::Down, Mods::default(), "");
    assert!(!app.mails.search.on && app.mails.search.finds());
    assert_eq!(app.mails.chosen, Some(2));
    // The folder it began in, too.
    click(&mut app, Target::Shelf(1));
    assert!(!app.mails.search.finds());
    assert_eq!(app.wants().last(), Some(&Want::List(HERE, 100)));
}

#[test]
fn nothing_found_still_leads_to_the_providers() {
    let mut app = found();
    write(&mut app, "x");
    app.heard(News::Found(query("rechnungx"), none()));
    app.wants();
    click(&mut app, Target::Further);
    assert_eq!(app.wants(), [Want::Further(query("rechnungx"))]);
}

#[test]
fn in_a_narrow_window_the_field_is_over_the_list() {
    let mut app = found();
    app.resize(M.min_width, M.min_height);
    assert_eq!(app.mails.search_place(app.width, app.height), None);
    ctrl_f(&mut app);
    let place = app.mails.search_place(app.width, app.height).unwrap();
    assert!(place.right() <= M.min_width as f32);
}
