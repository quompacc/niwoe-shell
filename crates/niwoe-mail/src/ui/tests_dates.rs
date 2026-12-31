//! The calendar, with made-up appointments.

use chrono::NaiveDate;
use niwoe_mail::cal::place::Place;
use niwoe_mail::cal::{Calendar, Happening, State};
use niwoe_mail::net::Trouble;
use niwoe_mail::post::News;
use niwoe_scene::keys::{Key, Mods};

use super::app::{App, Target, M};
use super::dates::{hours, When, CELLS};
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
    app.dates.today = day("2027-01-14");
    app.open_dates();
    let calendar = |id, name: &str, color| Calendar {
        id,
        account: 0,
        name: name.into(),
        color,
        shown: id != 3,
    };
    app.heard(News::Dates(0, State::Fresh));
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

pub fn connecting(width: i32, height: i32) -> App {
    let mut app = with_accounts(&["erika@icloud.com", "erika@gmx.de", "erika@gmail.com"]);
    app.resize(width, height);
    app.accounts.all[1].calendar = Some("https://caldav.gmx.net/".into());
    app.open_dates();
    press(&mut app, When::Accounts);
    app.heard(News::Dates(1, State::Stuck(Trouble::Rejected)));
    let at = Place::At("https://caldav.icloud.com/".parse().unwrap());
    app.dates_found(0, at);
    app.dates_found(2, Place::Browser);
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
    app.use_date(When::Sheet);
    assert!(app.dates.accounts);
    assert!(app.wants().contains(&Want::FindDates(0)));
    assert!(app.dates_button(0).is_none());
    app.dates_found(0, Place::At("https://caldav.icloud.com/".parse().unwrap()));
    assert_eq!(app.accounts.all[0].calendar, None);
    let (what, _, r) = app.dates_button(0).unwrap();
    let (x, y) = (f64::from(r.x + 3.0), f64::from(r.middle()));
    assert_eq!(app.at(x, y), Target::Date(what));
    press(&mut app, what);
    let at = app.accounts.all[0].calendar.as_deref();
    assert_eq!(at, Some("https://caldav.icloud.com/"));
    assert_eq!(app.wants(), [Want::Staff]);
    press(&mut app, When::Disconnect(0));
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
    assert!(!app.dates.on && app.desk.writing.is_some());
}
