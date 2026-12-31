use std::sync::Arc;

use niwoe_folder::browser::View;
use niwoe_folder::places::{Kind, Place};
use niwoe_folder::theme::Theme;
use niwoe_folder::Entry;
use niwoe_scene::keys::{Key, Mods};
use niwoe_scene::kit::Rect;
use niwoe_tokens::Files;

use super::app::{Action, App, Typing};
use super::layout::{Row, Target};
use super::menu::Choice;
use crate::settings::{Order, Settings};

const M: Files = Files::DEFAULT;
const NONE: Mods = Mods {
    ctrl: false,
    shift: false,
    alt: false,
};
const CTRL: Mods = Mods { ctrl: true, ..NONE };

pub fn entry(name: &str, mime: &str, size: u64, amount: &str, date: &str) -> Entry {
    let dir = mime == "inode/directory";
    Entry {
        theme: None,
        name: name.into(),
        key: name.to_lowercase().into(),
        dir,
        size: if dir { 0 } else { size },
        mtime: size as i64,
        mime: Arc::from(mime),
        kind: Arc::from(if dir { "Ordner" } else { "JPEG-Bild" }),
        hidden: name.starts_with('.'),
        filters: u64::MAX,
        date: date.into(),
        amount: amount.into(),
        chosen: false,
        from: None,
        place: "".into(),
        hit: None,
        used: 0,
        stored: None,
        more: niwoe_folder::More {
            made: size as i64,
            created: date.into(),
            owner: "mara".into(),
            rights: "rw-r--r--".into(),
        },
    }
}

/// The same as a list.
pub fn list_app() -> App {
    app(Settings {
        list: true,
        ..Settings::default()
    })
}

pub fn app(settings: Settings) -> App {
    let mut app = App::new(settings, "/home/mara".into(), "/home/mara/Bilder".into());
    let place = |kind, label: &str, path: &str, note: &str| Place {
        kind,
        label: label.into(),
        path: path.into(),
        note: note.into(),
    };
    app.set_places(vec![
        place(Kind::Home, "Persönlicher Ordner", "/home/mara", ""),
        place(
            Kind::Own(Theme::Documents),
            "Dokumente",
            "/home/mara/Dokumente",
            "",
        ),
        place(
            Kind::Own(Theme::Pictures),
            "Bilder",
            "/home/mara/Bilder",
            "",
        ),
        place(
            Kind::Own(Theme::Downloads),
            "Downloads",
            "/home/mara/Downloads",
            "",
        ),
        place(
            Kind::Device,
            "USB-Stick",
            "/run/media/mara/USB-Stick",
            "16 GB",
        ),
        place(Kind::Share, "ablage", "/mnt/server/ablage", ""),
    ]);
    app.resize(M.width, M.height);
    let g = app.browser.start();
    let dir = "inode/directory";
    let entries = vec![
        entry("Kamera", dir, 0, "214 Objekte", "21.12.2026"),
        entry("Urlaub 2026", dir, 0, "128 Objekte", "02.09.2026"),
        entry(
            "Bergsee am Morgen.jpg",
            "image/jpeg",
            48,
            "4,8 MB",
            "14.12.2026",
        ),
        entry("Abendlicht.jpg", "image/jpeg", 39, "3,9 MB", "11.12.2026"),
        entry("Küste.png", "image/png", 72, "7,2 MB", "30.11.2026"),
        entry(
            "Urlaub.zip",
            "application/zip",
            1900,
            "1,9 GB",
            "02.09.2026",
        ),
        entry(
            "Bildliste.pdf",
            "application/pdf",
            1,
            "188 kB",
            "01.09.2026",
        ),
        entry("Notizen.txt", "text/plain", 2, "2 kB", "01.09.2026"),
        entry(".album", dir, 0, "3 Objekte", "01.09.2026"),
    ];
    app.browser.receive(g, entries, true, None);
    app.arrange();
    app
}

fn at(app: &App, vis: usize) -> (f64, f64) {
    let r = app.grid.rect(vis, app.scroll);
    (f64::from(r.x + r.w / 2.0), f64::from(r.middle()))
}

fn place_rect(app: &App, i: usize) -> Rect {
    let is = |r: &&Row| matches!(r, Row::Place(p, _) if *p == i);
    app.rows.iter().find(is).map(Row::rect).unwrap()
}

fn click(app: &mut App, x: f64, y: f64, mods: Mods) -> Action {
    app.press(x, y, mods);
    app.release(x, y, mods)
}

#[test]
fn a_click_chooses_and_a_second_one_opens() {
    let mut a = app(Settings::default());
    let (x, y) = at(&a, 2);
    assert_eq!(a.hit(x, y), Target::Item(2));
    assert_eq!(click(&mut a, x, y, NONE), Action::Redraw);
    assert_eq!(a.title, "Abendlicht.jpg");
    let file = "/home/mara/Bilder/Abendlicht.jpg".into();
    assert_eq!(a.press(x, y, NONE), Action::Open(vec![file]));
    // A folder opens here.
    let (x, y) = at(&a, 0);
    click(&mut a, x, y, NONE);
    assert_eq!(a.press(x, y, NONE), Action::Read);
    assert_eq!(
        a.browser.dir,
        std::path::Path::new("/home/mara/Bilder/Kamera")
    );
    assert_eq!(a.back(), Action::Read);
    assert_eq!(a.browser.dir, std::path::Path::new("/home/mara/Bilder"));
}

#[test]
fn one_click_opens_when_set_and_ctrl_still_chooses() {
    let mut a = app(Settings {
        one_click: true,
        ..Settings::default()
    });
    let (x, y) = at(&a, 3);
    assert_eq!(click(&mut a, x, y, CTRL), Action::Redraw);
    assert_eq!(a.browser.chosen_sum().0, 1);
    assert!(matches!(click(&mut a, x, y, NONE), Action::Open(files) if files.len() == 1));
}

#[test]
fn the_buttons_show_only_while_the_pointer_is_in_the_window() {
    let mut a = app(Settings::default());
    assert!(!a.buttons_show());
    assert!(a.moved(700.0, 700.0));
    assert!(a.buttons_show());
    a.left();
    assert!(!a.buttons_show());
}

#[test]
fn the_menu_changes_the_view_and_a_click_beside_closes_it() {
    let mut a = app(Settings::default());
    let r = a.layout.buttons[3];
    let (x, y) = (f64::from(r.x + 5.0), f64::from(r.y + 5.0));
    click(&mut a, x, y, NONE);
    assert!(a.menu.is_some());
    a.choose(Choice::List(true));
    assert!(a.settings.list && a.grid.columns == 1 && a.menu.is_some());
    a.choose(Choice::Order(Order::Size));
    assert!(a.settings.descending);
    assert_eq!(&*a.browser.entry(2).unwrap().name, "Urlaub.zip");
    a.choose(Choice::Hidden);
    assert_eq!(a.browser.visible.len(), 9);
    // Beside it: only closed, nothing opened or chosen.
    let (x, y) = at(&a, 8);
    assert_eq!(click(&mut a, x, y, NONE), Action::Redraw);
    assert!(a.menu.is_none() && a.browser.chosen_sum().0 == 0);
    // Its own button closes it as well.
    let (x, y) = (f64::from(r.x + 5.0), f64::from(r.y + 5.0));
    click(&mut a, x, y, NONE);
    click(&mut a, x, y, NONE);
    assert!(a.menu.is_none());
}

#[test]
fn the_columns_are_chosen_at_the_heads_and_sort_the_list() {
    use super::columns::Column;
    let list = Settings {
        list: true,
        ..Settings::default()
    };
    let mut a = app(list);
    let heads = a.layout.heads;
    let (x, y) = (f64::from(heads.x + 60.0), f64::from(heads.y + 5.0));
    a.right(x, y);
    assert!(a.menu.as_ref().is_some_and(|m| m.columns.is_some()));
    a.choose(Choice::Column(Column::Kind));
    a.choose(Choice::Column(Column::Owner));
    // It stays open: one may want to choose more than one.
    assert!(a.menu.as_ref().is_some_and(|m| m.columns.is_some()));
    assert_eq!(
        a.settings.columns,
        [Column::Changed, Column::Size, Column::Owner]
    );
    let shown = a.columns();
    let (_, at, _) = shown.shown().find(|c| c.0 == Column::Owner).unwrap();
    a.menu = None;
    click(&mut a, f64::from(heads.x + at + 5.0), y, NONE);
    assert_eq!(a.settings.order, Order::Owner);
    assert!(!a.settings.descending);
}

#[test]
fn typing_searches_and_escape_brings_the_folder_back() {
    let mut a = app(Settings::default());
    assert_eq!(a.key(Key::Char('k'), NONE, "k"), Action::Read);
    assert_eq!(a.typing, Some(Typing::Search));
    a.key(Key::Char('ü'), NONE, "ü");
    assert!(matches!(&a.browser.view, View::Search { text, .. } if text == "kü"));
    let g = a.browser.generation;
    let hits = vec![entry("Küste.png", "image/png", 72, "7,2 MB", "30.11.2026")];
    a.browser.receive(g, hits, true, None);
    a.arrange();
    assert!(matches!(a.key(Key::Enter, NONE, "\r"), Action::Open(_)));
    assert_eq!(a.key(Key::Escape, NONE, ""), Action::Read);
    assert!(a.search.is_none() && a.browser.view == View::Folder);
}

#[test]
fn a_place_can_be_typed() {
    let mut a = app(Settings::default());
    a.key(Key::Char('l'), CTRL, "");
    assert_eq!(a.typing, Some(Typing::Location));
    a.paste("/usr/bin");
    assert_eq!(a.key(Key::Enter, NONE, "\r"), Action::Read);
    assert_eq!(a.browser.dir, std::path::Path::new("/usr/bin"));
    assert_eq!(a.typed_place("~/x"), std::path::Path::new("/home/mara/x"));
    assert_eq!(a.typed_place("lib"), std::path::Path::new("/usr/bin/lib"));
    a.key(Key::Char('l'), CTRL, "");
    a.paste("/gibt/es/nicht");
    assert_eq!(a.key(Key::Enter, NONE, "\r"), Action::Redraw);
    assert!(a.location.is_some());
}

#[test]
fn a_frame_chooses_and_shift_takes_a_range() {
    let mut a = app(Settings {
        details: false,
        ..Settings::default()
    });
    // Five tiles in a row.
    a.resize(1200, 760);
    let last = a.grid.rect(4, 0.0);
    let below = f64::from(a.grid.rect(7, 0.0).bottom()) + 30.0;
    assert_eq!(a.hit(f64::from(last.right()) - 2.0, below), Target::Files);
    a.press(f64::from(last.right()) - 2.0, below, NONE);
    let (x, y) = at(&a, 1);
    a.moved(x, y);
    // Four of the first row, two of the second.
    assert_eq!(a.browser.chosen_sum().0, 6);
    a.release(x, y, NONE);
    assert!(a.band.is_none() && a.browser.chosen_sum().0 == 6);
    let (x, y) = at(&a, 0);
    click(&mut a, x, y, NONE);
    let (x, y) = at(&a, 2);
    click(
        &mut a,
        x,
        y,
        Mods {
            shift: true,
            ..NONE
        },
    );
    assert_eq!(a.browser.chosen_sum().0, 3);
    a.key(Key::Char('a'), CTRL, "");
    assert_eq!(a.browser.chosen_sum().0, 8);
}

#[test]
fn places_crumbs_and_the_middle_button_lead_on() {
    let mut a = app(Settings::default());
    let r = place_rect(&a, 3);
    let (x, y) = (f64::from(r.x + 9.0), f64::from(r.middle()));
    let downloads = std::path::PathBuf::from("/home/mara/Downloads");
    assert_eq!(a.middle(x, y), Action::Window(downloads.clone()));
    assert_eq!(click(&mut a, x, y, NONE), Action::Read);
    assert_eq!(a.browser.dir, downloads);
    a.arrange();
    let c = a.crumbs[0].rect;
    click(&mut a, f64::from(c.x + 3.0), f64::from(c.middle()), NONE);
    assert_eq!(a.browser.dir, std::path::Path::new("/home/mara"));
    assert_eq!(a.press(100.0, 740.0, NONE), Action::Move);
}

#[test]
fn a_folder_that_is_still_read_is_not_called_empty() {
    let mut a = app(Settings::default());
    let r = place_rect(&a, 3);
    click(&mut a, f64::from(r.x + 9.0), f64::from(r.middle()), NONE);
    a.arrange();
    assert!(a.browser.loading && a.kind.is_empty(), "{}", a.kind);
    let generation = a.browser.generation;
    a.browser.receive(generation, Vec::new(), true, None);
    a.arrange();
    assert_eq!(a.kind, niwoe_folder::format::count(0));
}
