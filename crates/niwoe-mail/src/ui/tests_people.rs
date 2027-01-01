//! The contacts, with made-up people.

use niwoe_mail::cal::people;
use niwoe_mail::cal::place::Place;
use niwoe_mail::cal::{Calendar, Kind, State};
use niwoe_mail::post::News;
use niwoe_scene::keys::{Key, Mods};

use super::app::{Action, App, Target, M};
use super::area::Area;
use super::links::Join;
use super::mails::Want;
use super::people::{initials, Who};
use super::tests::{german, with_accounts, write};

const CARDS: [&str; 7] = [
    "FN:Mara Beispiel\nORG:Bootshaus e.V.\nTITLE:Kassenwartin\nEMAIL;type=HOME:mara@verein.example\n\
     EMAIL;type=WORK:kasse@verein.example\nTEL;type=CELL:+49 170 0000000\n\
     ADR;type=HOME:;;Uferweg 3;Musterstadt;;12345;Deutschland\nURL:https://verein.example/\n\
     BDAY:1604-05-09\nIMPP;X-SERVICE-TYPE=Signal:x-apple:mara.77\n\
     item1.X-ABRELATEDNAMES:Ben Muster\nitem1.X-ABLabel:_$!<Spouse>!$_\nNOTE:Hat den Schlüssel zum Bootshaus.\\n\\nAm besten abends anrufen.",
    "FN:Ben Muster\nEMAIL:ben@muster.example",
    "FN:Zahnarztpraxis Dr. Weiß\nTEL;type=WORK:030 0000000",
    "FN:Änne Probe\nTEL:030 1111111",
    "FN:Hafenamt\nORG:Hafenamt\nTITLE:Auskunft\\,Auskunft\nTEL:099-222-22\nTEL:017-022-22222",
    "FN:Theo van der Probe\nEMAIL:theo@probe.example",
    "ORG:Segelmacherei Tuch & Leine\nEMAIL:werft@probe.example",
];

fn book(id: i64, account: u32, name: &str) -> Calendar {
    Calendar {
        writable: true,
        id,
        account,
        kind: Kind::People,
        name: name.into(),
        color: None,
        shown: true,
    }
}

pub fn contacts(width: i32, height: i32) -> App {
    let mut app = with_accounts(&["erika@icloud.com", "erika@gmx.de"]);
    app.resize(width, height);
    for account in &mut app.accounts.all {
        account.contacts = Some("https://dav.example.org/".into());
    }
    app.go_to(Area::People);
    app.heard(News::Dates(0, Kind::People, State::Fresh));
    app.heard(News::Calendars(vec![
        book(1, 0, "card"),
        book(2, 1, "card"),
    ]));
    let cards = CARDS.iter().enumerate().filter_map(|(i, lines)| {
        let raw = format!("BEGIN:VCARD\nVERSION:3.0\n{lines}\nEND:VCARD\n");
        people::read((i as i64, 1 + i as i64 % 2), &raw)
    });
    let mut all: Vec<_> = cards.collect();
    for (i, contact) in all.iter_mut().enumerate().filter(|(i, _)| i % 3 == 0) {
        let made = image::RgbImage::from_fn(96, 96, |x, y| {
            let (dx, dy) = (x as f32 - 48.0, y as f32 - 40.0);
            let head = dx.hypot(dy) < 20.0 || dx.hypot(y as f32 - 100.0) < 38.0;
            let ground = [[120, 170, 200], [200, 160, 110], [130, 180, 130]][i / 3];
            image::Rgb(if head { [70, 60, 80] } else { ground })
        });
        contact.face = niwoe_scene::picture::jpeg(&made.into()).map(Into::into);
    }
    people::in_order(&mut all);
    app.heard(News::People(all));
    app.wants();
    app
}

pub fn opened(width: i32, height: i32) -> App {
    let mut app = contacts(width, height);
    app.use_who(Who::Contact(0));
    app
}

fn names(app: &App) -> Vec<String> {
    app.people.shown().map(|c| c.name.clone()).collect()
}

#[test]
fn contacts_are_in_order_and_found_by_anything_about_them() {
    let mut app = contacts(M.width, M.height);
    assert_eq!(names(&app)[..3], ["Änne Probe", "Ben Muster", "Hafenamt"]);
    let mut finds = |text: &str| {
        write(&mut app, text);
        let found = names(&app);
        app.key(Key::Escape, Mods::default(), "");
        found
    };
    assert_eq!(finds("bootshaus"), ["Mara Beispiel"]);
    assert_eq!(finds("49170"), ["Mara Beispiel"]);
    assert_eq!(finds("anne"), ["Änne Probe"]);
    assert_eq!(finds("probe theo"), ["Theo van der Probe"]);
    assert!(finds("niemand").is_empty());
    assert_eq!(names(&app).len(), 7);
    app.use_who(Who::Book(2));
    assert_eq!(names(&app).len(), 3);
}

#[test]
fn everything_can_be_pressed_where_it_is() {
    for (w, h) in [(M.width, M.height), (M.min_width, M.min_height)] {
        let mut app = contacts(w, h);
        let list = app.people_panes().list.unwrap();
        let ids: Vec<i64> = app.people.shown().map(|c| c.id).collect();
        for (i, id) in ids.into_iter().enumerate() {
            let r = app.person(i, list);
            let at = app.at(f64::from(r.x + 5.0), f64::from(r.middle()));
            assert_eq!(at, Target::Who(Who::Contact(id)));
        }
        app.use_who(Who::Contact(0));
        assert_eq!(app.people_panes().list.is_none(), w == M.min_width);
        let list = app.card_list().unwrap();
        for (i, row) in app.people.rows.iter().enumerate() {
            let y = list.y + row.top + row.height / 2.0;
            let at = app.at(f64::from(list.x + 9.0), f64::from(y));
            match row.way {
                Some(_) if y < list.bottom() => assert_eq!(at, Target::Who(Who::Row(i))),
                _ => assert_eq!(at, Target::Ground),
            }
        }
    }
}

#[test]
fn a_line_of_the_card_does_what_fits_it() {
    german(|| {
        let mut app = opened(M.width, M.height);
        let labels: Vec<_> = app.people.rows.iter().map(|r| r.label.as_str()).collect();
        let all = ["Privat", "Arbeit", "Mobil"];
        assert_eq!(labels[..3], all);
        assert_eq!(app.people.rows[6].lines, ["9. Mai"]);
        assert_eq!(labels[3], "Signal");
        assert_eq!(
            (labels[7], &*app.people.rows[7].lines[0]),
            ("Ehe", "Ben Muster")
        );
        app.use_who(Who::Row(2));
        assert_eq!(app.wants(), [Want::Copy("+49 170 0000000".into())]);
        assert_eq!(app.people.copied, Some(2));
        app.use_who(Who::Row(5));
        assert_eq!(app.wants(), [Want::Open("https://verein.example/".into())]);
        app.use_who(Who::Row(1));
        assert_eq!(app.area, Area::Mail);
        let letter = app.desk.writing.as_ref().unwrap().letter();
        assert_eq!(letter.to, "kasse@verein.example");
    });
}

#[test]
fn nothing_of_an_address_is_missing_in_a_small_window() {
    let app = opened(M.min_width, M.min_height);
    let first = &app.people.rows[0];
    assert!(first.lines.len() > 1);
    assert_eq!(first.lines.concat(), "mara@verein.example");
    assert_eq!(opened(M.width, M.height).people.rows[0].lines.len(), 1);
}

#[test]
fn the_arrows_go_through_the_list_and_enter_writes() {
    let mut app = contacts(M.width, M.height);
    let press = |app: &mut App, key| app.key(key, Mods::default(), "");
    press(&mut app, Key::Down);
    press(&mut app, Key::Down);
    assert_eq!(app.people.contact().unwrap().name, "Ben Muster");
    assert_eq!(press(&mut app, Key::Enter), Action::Redraw);
    let letter = app.desk.writing.as_ref().unwrap().letter();
    assert_eq!(letter.to, "ben@muster.example");
}

#[test]
fn contacts_are_connected_apart_from_the_calendar() {
    let mut app = with_accounts(&["erika@icloud.com"]);
    app.go_to(Area::People);
    assert!(app.links.on);
    assert!(app.wants().contains(&Want::FindPlace(0, Kind::People)));
    let at = Place::At("https://contacts.icloud.com/".parse().unwrap());
    app.place_found(0, Kind::People, at);
    app.use_link(Join::Connect(0));
    let account = &app.accounts.all[0];
    let at = account.contacts.as_deref();
    assert_eq!(at, Some("https://contacts.icloud.com/"));
    assert_eq!(account.calendar, None);
    assert_eq!(app.wants(), [Want::Staff]);
}

#[test]
fn initials_are_of_the_first_and_the_last_name() {
    let all = [
        "Mara Beispiel",
        "Theo van der Probe",
        "Hafenamt",
        "änne",
        "+49 1",
        "",
    ];
    assert_eq!(all.map(initials), ["MB", "TP", "H", "Ä", "1", ""]);
}
