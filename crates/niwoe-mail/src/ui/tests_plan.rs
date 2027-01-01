//! Making, changing and deleting appointments, as the user does it.

use chrono::{NaiveDate, NaiveTime};
use niwoe_mail::cal::change::{Every, Job};
use niwoe_mail::cal::write::NotDone;
use niwoe_mail::cal::View;
use niwoe_mail::net::Trouble;
use niwoe_mail::post::News;
use niwoe_scene::keys::{Key, Mods};

use super::app::{App, Target, M};
use super::dates::When;
use super::mails::Want;
use super::plan::Bit;
use super::plan_words::{read_day, read_hour};
use super::tests::{german, write};
use super::tests_dates::{january, viewed};
use super::tools::Do;

const SIZES: [(i32, i32); 2] = [(M.width, M.height), (M.min_width, M.min_height)];

/// Presses the middle of a part of the page.
fn press(app: &mut App, bit: Bit) {
    let area = app.plan_area();
    let form = app.dates.form.as_ref().unwrap();
    let inside = form.places.iter().find(|(b, _)| *b == bit);
    let (x, y) = match inside {
        Some((_, r)) => (
            area.x + r.x + r.w / 2.0,
            area.y + r.y + r.h.min(30.0) / 2.0 - form.scroll.0,
        ),
        None => {
            let r = app.plan_buttons().into_iter().find(|b| b.0 == bit);
            let r = r.unwrap().1;
            (r.x + r.w / 2.0, r.middle())
        }
    };
    let (x, y) = (f64::from(x), f64::from(y));
    assert_eq!(app.at(x, y), Target::Date(When::Bit(bit)));
    app.press(x, y, Mods::default());
    app.release(x, y);
    app.arrange();
}

/// Writes over what stands in a field.
fn fill(app: &mut App, bit: Bit, text: &str) {
    press(app, bit);
    let all = Mods {
        ctrl: true,
        ..Mods::default()
    };
    app.key(Key::Char('a'), all, "");
    write(app, text);
}

fn job(app: &mut App) -> Option<(u64, Job)> {
    app.wants().into_iter().find_map(|want| match want {
        Want::Write(number, job) => Some((number, job)),
        _ => None,
    })
}

/// The page for a new one on the 14th of January 2027.
pub fn begun(w: i32, h: i32) -> App {
    let mut app = january(w, h);
    app.wants();
    app.plan_new();
    app
}

pub fn filled(w: i32, h: i32) -> App {
    let mut app = begun(w, h);
    write(&mut app, "Elternabend");
    fill(&mut app, Bit::FromDay, "20.1.");
    fill(&mut app, Bit::FromHour, "1930");
    fill(&mut app, Bit::Place, "Schule, Raum 12");
    fill(&mut app, Bit::Notes, "Brezeln mitbringen");
    app
}

/// One of the appointments of January is open.
fn open(w: i32, h: i32, event: i64) -> App {
    let mut app = january(w, h);
    let h = app.dates.all.iter().find(|h| h.event == event).unwrap();
    let (day, key) = (h.start.date(), (h.event, h.start));
    app.turn_to(day);
    app.dates.open = Some(key);
    app.arrange();
    app.wants();
    app
}

pub fn changing(w: i32, h: i32) -> App {
    let mut app = open(w, h, 3);
    app.use_date(When::Change);
    app
}

pub fn failed(w: i32, h: i32) -> App {
    let mut app = filled(w, h);
    press(&mut app, Bit::Save);
    let (number, _) = job(&mut app).unwrap();
    let why = NotDone::Net(Trouble::Network);
    app.heard(News::Written(number, Err(why)));
    app
}

#[test]
fn days_and_times_are_read_the_way_people_write_them() {
    let like: NaiveDate = "2027-01-14".parse().unwrap();
    let day = |s: &str| read_day(s, like).map(|d| d.to_string());
    for text in ["3.2.2027", "03.02.27", " 3.2. ", "3.2", "2027-02-03"] {
        assert_eq!(day(text).as_deref(), Some("2027-02-03"), "{text}");
    }
    assert_eq!(day("20").as_deref(), Some("2027-01-20"));
    for odd in [
        "", "31.2.", "x", "1.1.1.1", "3/2", "2027-2", "3.2.127", "ä.ö",
    ] {
        assert_eq!(day(odd), None, "{odd}");
    }
    let hour = |s: &str| read_hour(s).map(|t: NaiveTime| t.format("%H:%M").to_string());
    for (text, is) in [
        ("9", "09:00"),
        ("19", "19:00"),
        ("930", "09:30"),
        ("1930", "19:30"),
        ("9.05", "09:05"),
        ("9:30 PM", "21:30"),
        ("12 am", "00:00"),
    ] {
        assert_eq!(hour(text).as_deref(), Some(is), "{text}");
    }
    for odd in ["", "24", "9:60", "x", "13 pm", "12345", "99é", "-1"] {
        assert_eq!(hour(odd), None, "{odd}");
    }
}

#[test]
fn a_new_one_is_handed_over_as_it_was_typed() {
    german(|| {
        for (w, h) in SIZES {
            let mut app = filled(w, h);
            press(&mut app, Bit::Every);
            app.act(Do::Every(Some(Every::Week)));
            press(&mut app, Bit::Calendar);
            // The one that is only for reading is not offered.
            let menu = &mut app.doing.as_mut().unwrap().menu;
            let second = menu.step(Some(Do::Into(1)), true);
            assert_eq!(second, Some(Do::Into(2)));
            assert_eq!(menu.step(second, true), Some(Do::Into(1)));
            app.act(Do::Into(2));
            press(&mut app, Bit::Save);
            let (number, what) = job(&mut app).unwrap();
            let Job::New { calendar, plan, .. } = what else {
                panic!("{what:?}")
            };
            assert_eq!((calendar, &*plan.title), (2, "Elternabend"));
            assert_eq!(plan.start.to_string(), "2027-01-20 19:30:00");
            // The end went along.
            assert_eq!(plan.end.to_string(), "2027-01-20 20:30:00");
            assert_eq!(plan.every, Some(Every::Week));
            assert_eq!(&*plan.place, "Schule, Raum 12");
            // A second click, or a letter, does nothing now.
            app.use_bit(Bit::Save);
            write(&mut app, "x");
            assert_eq!(job(&mut app), None);
            app.heard(News::Written(number, Ok(())));
            assert!(app.dates.form.is_none());
            assert_eq!(app.dates.day.to_string(), "2027-01-20");
        }
    });
}

#[test]
fn what_failed_stays_and_goes_out_under_the_same_name() {
    german(|| {
        let mut app = filled(M.width, M.height);
        let name = |app: &mut App| {
            press(app, Bit::Save);
            match job(app) {
                Some((number, Job::New { name, .. })) => (number, name),
                other => panic!("{other:?}"),
            }
        };
        let (number, first) = name(&mut app);
        // That of another one does not count.
        app.heard(News::Written(number + 7, Ok(())));
        assert!(app.dates.form.is_some());
        let why = NotDone::Net(Trouble::Timeout);
        app.heard(News::Written(number, Err(why)));
        let form = app.dates.form.as_ref().unwrap();
        assert_eq!(form.plan().title, "Elternabend");
        assert!(!form.warning.1.is_empty());
        assert_eq!(name(&mut app).1, first);
    });
}

#[test]
fn whole_days_end_on_the_day_that_is_written_there() {
    german(|| {
        let mut app = begun(M.width, M.height);
        press(&mut app, Bit::WholeDay);
        fill(&mut app, Bit::ToDay, "16.1.");
        press(&mut app, Bit::Save);
        let Some((_, Job::New { plan, .. })) = job(&mut app) else {
            panic!()
        };
        assert!(plan.whole_day);
        assert_eq!(plan.start.to_string(), "2027-01-14 00:00:00");
        assert_eq!(plan.end.to_string(), "2027-01-17 00:00:00");
    });
}

#[test]
fn what_makes_no_sense_is_not_handed_over() {
    german(|| {
        for (bit, text) in [
            (Bit::FromDay, "31.2."),
            (Bit::ToHour, "25"),
            (Bit::ToDay, "1.1."),
        ] {
            let mut app = begun(M.width, M.height);
            fill(&mut app, bit, text);
            press(&mut app, Bit::Save);
            assert_eq!(job(&mut app), None);
            let form = app.dates.form.as_ref().unwrap();
            assert!(!form.warning.1.is_empty(), "{text}");
        }
        // On the way to another field it is what it was again.
        let mut app = begun(M.width, M.height);
        fill(&mut app, Bit::FromDay, "31.2.");
        press(&mut app, Bit::Place);
        let form = app.dates.form.as_ref().unwrap();
        assert_eq!(form.field(Bit::FromDay).unwrap().text, "14.01.2027");
    });
}

#[test]
fn a_day_that_is_clicked_is_that_of_a_new_one_only() {
    german(|| {
        let mut app = begun(M.width, M.height);
        // Monday, the 18th.
        app.use_date(When::Day(21));
        let plan = app.dates.form.as_ref().unwrap().plan();
        assert_eq!(plan.start.to_string(), "2027-01-18 11:00:00");
        assert_eq!(plan.end.to_string(), "2027-01-18 12:00:00");
        let mut app = changing(M.width, M.height);
        app.use_date(When::Day(21));
        let plan = app.dates.form.as_ref().unwrap().plan();
        assert_eq!(plan.start.to_string(), "2027-01-14 19:00:00");
    });
}

#[test]
fn a_change_says_what_it_was_and_nothing_changed_is_no_change() {
    german(|| {
        for (w, h) in SIZES {
            let mut app = changing(w, h);
            press(&mut app, Bit::Save);
            assert!(job(&mut app).is_none() && app.dates.form.is_none());
            let mut app = changing(w, h);
            fill(&mut app, Bit::FromHour, "18");
            press(&mut app, Bit::Save);
            let (number, what) = job(&mut app).unwrap();
            let Job::Change {
                event,
                before,
                plan,
            } = what
            else {
                panic!("{what:?}")
            };
            assert_eq!(
                (event, before.start.to_string()),
                (3, "2027-01-14 19:00:00".into())
            );
            assert_eq!(plan.start.to_string(), "2027-01-14 18:00:00");
            assert_eq!(plan.title, before.title);
            app.heard(News::Written(number, Ok(())));
            assert_eq!(app.dates.open, Some((3, plan.start)));
        }
    });
}

#[test]
fn deleting_asks_first_and_tells_when_it_did_not_work() {
    for (w, h) in SIZES {
        let mut app = open(w, h, 2);
        let r = app.tool_place(When::Delete).unwrap();
        let (x, y) = (f64::from(r.x + r.w / 2.0), f64::from(r.middle()));
        assert_eq!(app.at(x, y), Target::Date(When::Delete));
        app.press(x, y, Mods::default());
        app.release(x, y);
        assert!(job(&mut app).is_none() && app.doing.is_some());
        app.act(Do::DropDate(false));
        let (number, what) = job(&mut app).unwrap();
        let all = Job::Delete {
            event: 2,
            only: None,
        };
        assert_eq!(what, all);
        // Not twice.
        app.use_date(When::Delete);
        assert!(app.doing.is_none());
        app.heard(News::Written(number, Err(NotDone::Refused)));
        assert!(app.dates.open.is_some() && !app.dates.warning.1.is_empty());
        app.use_date(When::Delete);
        app.act(Do::DropDate(false));
        let (number, _) = job(&mut app).unwrap();
        app.heard(News::Written(number, Ok(())));
        assert_eq!(app.dates.open, None);
    }
}

#[test]
fn of_a_series_one_can_go_and_its_times_stay() {
    let mut app = open(M.width, M.height, 2);
    app.dates.all.iter_mut().for_each(|h| h.repeats = true);
    app.use_date(When::Delete);
    app.act(Do::DropDate(true));
    let Some((_, Job::Delete { only, .. })) = job(&mut app) else {
        panic!()
    };
    assert_eq!(only.unwrap().to_string(), "2027-01-14 09:30:00");
    let mut app = open(M.width, M.height, 2);
    app.dates.all.iter_mut().for_each(|h| h.repeats = true);
    app.use_date(When::Change);
    let form = app.dates.form.as_ref().unwrap();
    assert!(!form.is_free(Bit::FromDay) && form.is_free(Bit::Title));
    app.use_bit(Bit::WholeDay);
    assert!(!app.dates.form.as_ref().unwrap().whole_day);
}

#[test]
fn what_others_are_invited_to_or_is_for_reading_only_stays() {
    for guests in [true, false] {
        let mut app = open(M.width, M.height, 2);
        match guests {
            true => app.dates.all.iter_mut().for_each(|h| h.guests = true),
            false => app
                .dates
                .calendars
                .iter_mut()
                .for_each(|c| c.writable = false),
        }
        app.arrange();
        assert!(app.tool_place(When::Change).is_none());
        app.use_date(When::Change);
        app.use_date(When::Delete);
        assert!(app.dates.form.is_none() && app.doing.is_none());
        assert_eq!(app.side().contains(&Target::New), guests);
    }
}

#[test]
fn what_was_typed_goes_only_after_a_question() {
    let mut app = begun(M.width, M.height);
    app.key(Key::Escape, Mods::default(), "");
    assert!(app.dates.form.is_none());
    let mut app = begun(M.width, M.height);
    write(&mut app, "x");
    app.key(Key::Escape, Mods::default(), "");
    assert!(app.dates.form.is_some() && app.doing.is_some());
    app.act(Do::DropPlan);
    assert!(app.dates.form.is_none());
}

#[test]
fn every_view_has_room_for_the_page() {
    for view in [View::Day, View::Week, View::Month, View::Year] {
        for (w, h) in SIZES {
            let mut app = viewed(view, w, h);
            app.plan_new();
            for bit in [Bit::Title, Bit::WholeDay, Bit::FromDay, Bit::Cancel] {
                press(&mut app, bit);
                if app.dates.form.is_none() {
                    break;
                }
            }
        }
    }
}
