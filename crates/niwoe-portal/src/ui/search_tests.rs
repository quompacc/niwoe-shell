use std::path::Path;
use std::sync::Arc;

use super::*;
use crate::files::places::Place;
use crate::files::theme::Theme;
use crate::ui::dialog::tests::{entry, previews, sample};

fn hit(name: &str, dir: &str, place: &str, query: &str) -> crate::files::Entry {
    let mut e = entry(name, false, 3_000, u64::MAX);
    e.mime = Arc::from("text/plain");
    e.from = Some(Arc::from(Path::new(dir)));
    e.place = place.into();
    e.hit = crate::files::search::find(name, query);
    e
}

/// The open dialog searching for "notiz" in the home folder.
fn searching(found: bool) -> Dialog {
    let mut d = sample(false);
    d.browser.set_filter(Some(1));
    d.places.push(Place {
        kind: Kind::Bookmark,
        label: "Projekte".into(),
        path: "/home/ed/Projekte".into(),
        note: String::new(),
    });
    d.start_search("notiz");
    let g = d.set_scope(true);
    let Action::List(g) = g else { panic!() };
    let hits = if found {
        vec![
            hit(
                "Notizen Umzug.txt",
                "/home/ed/Dokumente/Haushalt",
                "Dokumente › Haushalt",
                "notiz",
            ),
            hit(
                "Einkaufsnotiz.md",
                "/home/ed/Dokumente",
                "Dokumente",
                "notiz",
            ),
            hit(
                "Besprechungsnotizen.odt",
                "/home/ed/Projekte/Verein",
                "Projekte › Verein",
                "notiz",
            ),
            hit(
                "notiz-vorlage.txt",
                "/home/ed/Vorlagen",
                "Vorlagen",
                "notiz",
            ),
        ]
    } else {
        Vec::new()
    };
    d.browser.receive(g, hits, true, None);
    d.relayout();
    d
}

#[test]
fn typing_starts_a_search_and_escape_ends_it() {
    let mut d = sample(false);
    let none = Mods::default();
    assert!(matches!(d.key(Key::Char('n'), none, "n"), Action::List(_)));
    assert!(matches!(d.browser.view, View::Search { ref text, .. } if text == "n"));
    d.key(Key::Char('o'), none, "o");
    assert_eq!(d.search.as_ref().unwrap().field.text, "no");
    let action = d.set_scope(true);
    assert!(matches!(action, Action::List(_)));
    assert!(matches!(d.browser.view, View::Search { ref root, .. } if root == d.home()));
    d.key(Key::BackSpace, none, "");
    d.key(Key::BackSpace, none, "");
    assert_eq!(d.browser.view, View::Folder);
    assert!(d.search.is_some());
    d.key(Key::Escape, none, "");
    assert!(d.search.is_none());
}

#[test]
fn hits_show_their_folder_and_alt_enter_goes_there() {
    let mut d = searching(true);
    assert!(d.scope[0].w > 0.0 && d.scope[1].w > 0.0);
    assert_eq!(d.scope_count(), "4 Treffer · Namen");
    d.key(Key::Down, Mods::default(), "");
    assert_eq!(d.browser.focus, Some(0));
    let focused = d.browser.focused().unwrap().name.clone();
    let alt = Mods {
        alt: true,
        ..Mods::default()
    };
    assert!(matches!(d.key(Key::Enter, alt, ""), Action::List(_)));
    assert!(d.search.is_none());
    assert_eq!(d.browser.view, View::Folder);
    let dir = match &*focused {
        "Besprechungsnotizen.odt" => "/home/ed/Projekte/Verein",
        "Einkaufsnotiz.md" => "/home/ed/Dokumente",
        "notiz-vorlage.txt" => "/home/ed/Vorlagen",
        _ => "/home/ed/Dokumente/Haushalt",
    };
    assert_eq!(d.browser.dir, Path::new(dir));
}

#[test]
fn no_hits_offer_a_wider_search() {
    let mut d = sample(false);
    d.start_search("steuer");
    let Action::List(g) = d.run_search() else {
        panic!()
    };
    d.browser.receive(g, Vec::new(), true, None);
    d.relayout();
    let hold = d.hold.as_ref().expect("no hits");
    assert_eq!(hold.title, "Nichts gefunden für „steuer“");
    assert_eq!(hold.buttons[0].0, "Im persönlichen Ordner suchen");
    assert!(matches!(d.hold_fix(0), Action::List(_)));
    assert!(matches!(d.browser.view, View::Search { ref root, .. } if root == d.home()));
}

#[test]
fn ctrl_d_marks_the_open_folder_and_the_context_menu_takes_it_out() {
    let mut d = sample(false);
    let ctrl = Mods {
        ctrl: true,
        ..Mods::default()
    };
    d.browser.focus = None;
    let dir = d.browser.dir.clone();
    assert_eq!(d.key(Key::Char('d'), ctrl, ""), Action::Bookmark(dir));
    // Always in the sidebar: nothing to add.
    d.places[1].kind = Kind::Own(Theme::Documents);
    let dir = d.places[1].path.clone();
    let open = std::mem::replace(&mut d.browser.dir, dir);
    assert_eq!(d.key(Key::Char('d'), ctrl, ""), Action::None);
    d.browser.dir = open;
    // A folder that is no bookmark yet.
    d.places[1].kind = Kind::Share;
    d.relayout();
    let Some(crate::ui::sidebar::Row::Place(_, r)) = d
        .side
        .iter()
        .find(|r| matches!(r, crate::ui::sidebar::Row::Place(1, _)))
        .copied()
    else {
        panic!()
    };
    d.context_at((r.x + 4.0) as f64, (r.y + 4.0) as f64);
    let c = d.context.clone().expect("a menu");
    assert!(c.adds);
    let (x, y) = ((c.row.x + 2.0) as f64, (c.row.y + 2.0) as f64);
    assert_eq!(d.hit(x, y), Target::Context);
    assert_eq!(
        d.activate(Target::Context),
        Action::Bookmark("/home/ed/Dokumente".into())
    );
}

#[test]
fn recent_files_come_by_their_use() {
    let mut d = sample(false);
    let Action::List(g) = d.show_recent() else {
        panic!()
    };
    let mut a = hit("alt.pdf", "/home/ed", "Persönlicher Ordner", "");
    a.used = 10;
    let mut b = hit("neu.pdf", "/home/ed/Dokumente", "Dokumente", "");
    b.used = 20;
    d.browser.set_filter(Some(1));
    d.browser.receive(g, vec![a, b], true, None);
    assert_eq!(d.browser.entry(0).unwrap().name.as_ref(), "neu.pdf");
    assert_eq!(d.current_place(), None);
    d.relayout();
    assert_eq!(d.crumbs[0].label.as_ref(), "Zuletzt verwendet");
}

#[test]
fn search_pictures() {
    previews("suche", || {
        let mut d = searching(true);
        d.browser.focus_to(0, false, false);
        d.after_choice();
        d
    });
    previews("suche-leer", || searching(false));
    previews("zuletzt", || {
        let mut d = sample(false);
        let Action::List(g) = d.show_recent() else {
            panic!()
        };
        let mut a = hit("Rechnung März.pdf", "/home/ed/Dokumente", "Dokumente", "");
        a.used = 20;
        let mut b = hit("Notizen.txt", "/home/ed", "Persönlicher Ordner", "");
        b.used = 10;
        d.browser.set_filter(Some(1));
        d.browser.receive(g, vec![a, b], true, None);
        d.relayout();
        d
    });
    previews("kontext", || {
        let mut d = sample(false);
        let r = d
            .side
            .iter()
            .find_map(|r| match r {
                crate::ui::sidebar::Row::Place(1, r) => Some(*r),
                _ => None,
            })
            .unwrap();
        d.context_at((r.x + 60.0) as f64, (r.y + 10.0) as f64);
        d.hover = Target::Context;
        d
    });
}
