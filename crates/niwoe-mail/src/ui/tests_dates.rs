//! The calendar, with made-up appointments.

use chrono::NaiveDate;
use niwoe_mail::cal::place::Place;
use niwoe_mail::cal::{Calendar, Happening, Kind, State, View};
use niwoe_mail::net::Trouble;
use niwoe_mail::post::News;
use niwoe_scene::keys::{Key, Mods};

use super::app::{App, Target, M};
use super::area::{Area, AREAS};
use super::dates::{hours, When, CELLS};
use super::links::Join;
use super::mails::Want;
use super::tests::{german, with_accounts};

fn day(text: &str) -> NaiveDate {
    text.parse().unwrap()
}

fn happening(event: i64, calendar: i64, title: &str, from: &str, to: &str) -> Happening {
    let at = |s: &str| s.parse().unwrap();
    Happening {
        event,
        calendar,
        title: title.into(),
        place: String::new(),
        notes: String::new(),
        start: at(from),
        end: at(to),
        whole_day: from.ends_with("T00:00:00") && to.ends_with("T00:00:00"),
        repeats: false,
        cancelled: false,
        guests: false,
    }
}

fn press(app: &mut App, what: When) {
    app.use_date(what);
}

/// January 2027, two accounts, three calendars.
pub fn january(width: i32, height: i32) -> App {
    let mut app = with_accounts(&["erika@gmx.de", "erika@ik.me"]);
    app.accounts.all[0].calendar = Some("https://caldav.gmx.net/".into());
    app.resize(width, height);
    app.dates.now = "2027-01-14T10:40:00".parse().unwrap();
    app.open_dates();
    let calendar = |id, name: &str, color| Calendar {
        id,
        account: 0,
        kind: Kind::Dates,
        name: name.into(),
        color,
        shown: id != 3,
        writable: id != 3,
    };
    app.heard(News::Dates(0, Kind::Dates, State::Fresh));
    app.heard(News::Calendars(vec![
        calendar(1, "Privat", Some([0x2f, 0x9e, 0x6e])),
        calendar(2, "Verein", Some([0xe0, 0x7a, 0x3f])),
        calendar(3, "Feiertage", Some([0xd0, 0x4f, 0x6b])),
    ]));
    let mut all = vec![
        happening(
            1,
            2,
            "Winterlager",
            "2027-01-08T00:00:00",
            "2027-01-11T00:00:00",
        ),
        happening(
            2,
            1,
            "Zahnarzt",
            "2027-01-14T09:30:00",
            "2027-01-14T10:15:00",
        ),
        happening(
            3,
            2,
            "Vorstandssitzung im Bootshaus mit Kassenbericht",
            "2027-01-14T19:00:00",
            "2027-01-14T21:00:00",
        ),
        happening(
            4,
            1,
            "Geburtstag Anna",
            "2027-01-14T00:00:00",
            "2027-01-15T00:00:00",
        ),
        happening(
            5,
            1,
            "Nachtzug nach Wien",
            "2027-01-22T21:40:00",
            "2027-01-23T07:05:00",
        ),
        happening(6, 1, "Müll", "2027-01-05T07:00:00", "2027-01-05T07:00:00"),
        happening(
            7,
            2,
            "Training",
            "2027-01-19T18:00:00",
            "2027-01-19T19:30:00",
        ),
        happening(
            8,
            2,
            "Training",
            "2027-01-26T18:00:00",
            "2027-01-26T19:30:00",
        ),
    ];
    all[2].place = "Bootshaus, Uferweg 3".into();
    all[2].notes =
        "Bitte die Belege mitbringen.\n\nTagesordnung: Kasse, Sommerfest, Verschiedenes.".into();
    all[6].cancelled = true;
    all[7].repeats = true;
    all.extend(
        (10..16).map(|i| happening(i, 1, "Termin", "2027-01-28T08:00:00", "2027-01-28T09:00:00")),
    );
    niwoe_mail::cal::dates::in_order(&mut all);
    app.heard(News::Days(app.dates.span(), all));
    app.wants();
    app
}

pub fn opened(width: i32, height: i32) -> App {
    let mut app = january(width, height);
    let long = |e: &super::dates::Entry| app.dates.all[e.which].event == 3;
    let i = app.dates.entries.iter().position(long).unwrap();
    press(&mut app, When::Event(i));
    app
}

/// The same in another view.
pub fn viewed(view: View, width: i32, height: i32) -> App {
    let mut app = january(width, height);
    press(&mut app, When::View(view));
    let all = [
        ("Frühstück mit Ben", "09:00", "10:30"),
        ("Telefonat", "10:00", "10:30"),
        ("Einkaufen", "17:15", "18:00"),
    ];
    let more = all.iter().enumerate().map(|(i, (title, from, to))| {
        let at = |t: &str| format!("2027-01-14T{t}:00");
        happening(20 + i as i64, 1 + i as i64 % 2, title, &at(from), &at(to))
    });
    let mut all: Vec<_> = app.dates.all.iter().cloned().chain(more).collect();
    niwoe_mail::cal::dates::in_order(&mut all);
    app.heard(News::Days(app.dates.span(), all));
    app.wants();
    app
}

/// A week with one of its appointments open.
pub fn week_opened(width: i32, height: i32) -> App {
    let mut app = viewed(View::Week, width, height);
    let long = |b: &super::hours::Block| app.dates.all[b.which].event == 3;
    let i = app.dates.blocks.iter().position(long).unwrap();
    press(&mut app, When::Block(i));
    app
}

pub fn connecting(width: i32, height: i32) -> App {
    let mut app = with_accounts(&["erika@icloud.com", "erika@gmx.de", "erika@gmail.com"]);
    app.resize(width, height);
    app.accounts.all[1].calendar = Some("https://caldav.gmx.net/".into());
    app.open_dates();
    app.use_link(Join::Page);
    app.heard(News::Dates(1, Kind::Dates, State::Stuck(Trouble::Rejected)));
    let at = Place::At("https://caldav.icloud.com/".parse().unwrap());
    app.place_found(0, Kind::Dates, at);
    app.place_found(2, Kind::Dates, Place::Browser);
    app
}

#[test]
fn the_sheet_begins_on_monday_and_every_place_is_its_own() {
    let mut app = january(M.width, M.height);
    assert_eq!(app.dates.cell_day(0), day("2026-12-28"));
    for size in [
        (M.width, M.height),
        (M.min_width, M.min_height),
        (2600, 1500),
    ] {
        app.resize(size.0, size.1);
        (app.frame.minimize, app.frame.fill) = (true, true);
        for i in 0..CELLS {
            let r = app.cell(i);
            let (x, y) = (f64::from(r.x + r.w / 2.0), f64::from(r.middle()));
            assert_eq!(app.at(x, y), Target::Date(When::Day(i)), "{size:?}");
        }
        for (what, r) in app.turners() {
            let (x, y) = (f64::from(r.x + r.w / 2.0), f64::from(r.middle()));
            assert_eq!(app.at(x, y), Target::Date(what), "{size:?}");
        }
    }
}

#[test]
fn turning_asks_for_the_days_and_a_late_answer_is_not_shown() {
    let mut app = january(M.width, M.height);
    let before = app.dates.span();
    press(&mut app, When::Next);
    assert_eq!(
        app.dates.title(),
        format!("{} 2027", niwoe_scene::clock::month_word(1))
    );
    let (from, to) = app.dates.span();
    assert_eq!(app.wants(), [Want::Days(from, to)]);
    app.heard(News::Days((from, to), Vec::new()));
    app.heard(News::Days(
        before,
        vec![happening(
            1,
            1,
            "Alt",
            "2027-02-01T08:00:00",
            "2027-02-01T09:00:00",
        )],
    ));
    assert!(app.dates.all.is_empty());
    press(&mut app, When::Previous);
    // Back in the month it is, today is chosen.
    assert_eq!(app.dates.day, day("2027-01-14"));
    // Within the month nobody is asked.
    app.wants();
    app.key(Key::Right, Mods::default(), "");
    assert_eq!((app.dates.day, app.wants().len()), (day("2027-01-15"), 0));
}

#[test]
fn a_day_has_what_lasts_over_it() {
    german(|| {
        let mut app = january(M.width, M.height);
        assert_eq!(app.dates.entries.len(), 3);
        let first = app.dates.entries[0].which;
        assert_eq!(app.dates.all[first].title, "Geburtstag Anna");
        assert_eq!(app.dates.day_title(), "Donnerstag, 14. Januar");
        let on = |app: &App, d: &str| app.dates.on_day(day(d)).count();
        assert_eq!([on(&app, "2027-01-10"), on(&app, "2027-01-11")], [1, 0]);
        assert_eq!(on(&app, "2027-01-23"), 1);
        let told = |event| {
            let mut all = app.dates.all.iter();
            hours(all.find(|h| h.event == event).unwrap())
        };
        assert_eq!(told(1), "08.01.2027 – 10.01.2027");
        assert_eq!(told(2), "09:30 – 10:15");
        assert_eq!(told(4), "Ganztägig");
        assert_eq!(told(5), "22.01.2027, 21:40 – 23.01.2027, 07:05");
        assert_eq!(told(6), "07:00");
        assert_eq!(told(7), "Abgesagt · 18:00 – 19:30");
        let closed = app.dates.height;
        app = opened(M.width, M.height);
        assert!(app.dates.height > closed);
    });
}

#[test]
fn nobody_is_asked_before_the_user_connects() {
    let mut app = with_accounts(&["erika@icloud.com"]);
    app.go_to(Area::Dates);
    assert!(app.links.on);
    assert!(app.wants().contains(&Want::FindPlace(0, Kind::Dates)));
    assert!(app.link_button(0).is_none());
    app.place_found(
        0,
        Kind::Dates,
        Place::At("https://caldav.icloud.com/".parse().unwrap()),
    );
    assert_eq!(app.accounts.all[0].calendar, None);
    let (what, _, r) = app.link_button(0).unwrap();
    let (x, y) = (f64::from(r.x + 3.0), f64::from(r.middle()));
    assert_eq!(app.at(x, y), Target::Join(what));
    app.use_link(what);
    let at = app.accounts.all[0].calendar.as_deref();
    assert_eq!(at, Some("https://caldav.icloud.com/"));
    assert_eq!(app.wants(), [Want::Staff]);
    app.use_link(Join::Disconnect(0));
    assert_eq!(app.accounts.all[0].calendar, None);
    // Somebody else's page closes it.
    app.key(
        Key::Char('n'),
        Mods {
            ctrl: true,
            ..Mods::default()
        },
        "",
    );
    assert!(app.area == Area::Mail && app.desk.writing.is_some());
}

fn middle(r: niwoe_scene::kit::Rect) -> (f64, f64) {
    (f64::from(r.x + r.w / 2.0), f64::from(r.middle()))
}

#[test]
fn every_part_of_every_view_can_be_pressed() {
    for view in [View::Day, View::Week, View::Month, View::Year] {
        for (w, h) in [
            (M.width, M.height),
            (M.min_width, M.min_height),
            (2600, 1500),
        ] {
            let mut app = viewed(view, w, h);
            (app.frame.minimize, app.frame.fill) = (true, true);
            let mut parts: Vec<_> = app.dates_views().1.map(|v| (When::View(v.0), v.1)).into();
            parts.extend(app.small_turners());
            parts.extend(app.turners());
            let small = app.dates_small();
            let day = |i| (When::Small(i), super::dates_place::small_cell(small, i));
            parts.extend((0..CELLS).map(day));
            let list = app.hours_area();
            for (i, block) in app.dates.blocks.iter().enumerate() {
                let r = app.block(block);
                if list.contains(middle(r).0, middle(r).1) {
                    parts.push((When::Block(i), r));
                }
            }
            for (what, r) in parts {
                let (x, y) = middle(r);
                assert_eq!(app.at(x, y), Target::Date(what), "{view:?} {w}x{h}");
            }
            for (i, area) in AREAS.into_iter().enumerate() {
                let (x, y) = middle(app.area_place(i));
                assert_eq!(app.at(x, y), Target::Area(area));
            }
        }
    }
}

#[test]
fn a_view_asks_for_its_days_and_is_remembered() {
    german(|| {
        let mut app = january(M.width, M.height);
        let asked = |from, to| Want::Days(day(from), day(to));
        press(&mut app, When::View(View::Week));
        let week = asked("2027-01-11", "2027-01-17");
        assert_eq!(app.wants(), [Want::Accounts, week]);
        assert_eq!(app.accounts.view, View::Week);
        assert_eq!(app.dates.title(), "KW 2 · Januar 2027");
        press(&mut app, When::Next);
        assert_eq!(app.wants(), [asked("2027-01-18", "2027-01-24")]);
        press(&mut app, When::View(View::Year));
        app.wants();
        press(&mut app, When::Next);
        assert_eq!(app.dates.title(), "2028");
        assert_eq!(app.wants(), [asked("2028-01-01", "2028-12-31")]);
        // Friday, the 4th of February.
        press(&mut app, When::Inside(1, 4));
        assert_eq!(
            (app.dates.view, app.dates.day),
            (View::Day, day("2028-02-04"))
        );
        press(&mut app, When::Previous);
        assert_eq!(app.dates.title(), "Donnerstag, 3. Februar 2028");
        press(&mut app, When::Today);
        assert_eq!(app.dates.day, day("2027-01-14"));
        press(&mut app, When::View(View::Month));
        press(&mut app, When::Week(0));
        assert_eq!(app.dates.span(), (day("2026-12-28"), day("2027-01-03")));
        assert_eq!(app.dates.title(), "KW 53 · Dezember 2026");
    });
}

#[test]
fn something_over_the_hours_opens_on_the_page_of_its_day() {
    for (w, h) in [(M.width, M.height), (M.min_width, M.min_height)] {
        let mut app = viewed(View::Week, w, h);
        let of = |app: &App, event| {
            let mut blocks = app.dates.blocks.iter();
            blocks.position(|b| app.dates.all[b.which].event == event)
        };
        let training = of(&app, 3).unwrap();
        press(&mut app, When::Block(training));
        assert!(app.sheet().day.is_some_and(|r| r.h > 100.0));
        assert!(app.dates.open.is_some_and(|o| o.0 == 3));
        assert!(app.dates.entries.iter().any(|e| !e.more.is_empty()));
        let training = of(&app, 3).unwrap();
        press(&mut app, When::Block(training));
        assert_eq!(app.dates.open, None);
    }
}

#[test]
fn mail_and_calendar_keep_what_is_open() {
    let mut app = january(M.width, M.height);
    app.go_to(Area::Mail);
    assert!(app.side().contains(&Target::New));
    assert!(!app.side().iter().any(|t| matches!(t, Target::Date(_))));
    app.write_new(Default::default());
    app.go_to(Area::Dates);
    assert!(app.desk.writing.is_some() && !app.shows_mails());
    app.go_to(Area::Mail);
    assert!(app.desk.writing.is_some());
}

#[test]
fn calendars_of_several_accounts_have_their_names_over_them() {
    let mut app = january(M.width, M.height);
    assert_eq!(app.side().len(), 4);
    let mut all = app.dates.calendars.clone();
    all[2].account = 1;
    app.heard(News::Calendars(all));
    let owner = |id| Target::Date(When::Owner(id));
    let own = |id| Target::Date(When::Calendar(id));
    assert_eq!(
        app.side(),
        [Target::New, owner(0), own(1), own(2), owner(1), own(3)]
    );
}
