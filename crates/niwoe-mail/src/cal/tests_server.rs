//! What servers say, and one real server (`tools/mail/caldav.sh`).

use std::sync::{Arc, Mutex};

use url::Url;
use zeroize::Zeroizing;

use super::change::{Every, Job, Plan};
use super::dav::{self, Item};
use super::faces::Face;
use super::http::Login;
use super::sync::{portraits, round, Tell};
use super::write::{there, NotDone};
use super::{dates, Kind};
use crate::store::tests::{again, store};

/// The way iCloud answers: its own names for the spaces, calendars beside
/// lists of tasks, a colour with four parts.
const LIST: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<multistatus xmlns="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav">
<response><href>/1/calendars/</href><propstat><prop><resourcetype><collection/></resourcetype></prop>
<status>HTTP/1.1 200 OK</status></propstat></response>
<response><href>/1/calendars/home/</href>
<propstat><prop><resourcetype><collection/><C:calendar/></resourcetype><displayname>Privat</displayname>
<getctag xmlns="http://calendarserver.org/ns/">T1</getctag>
<calendar-color xmlns="http://apple.com/ns/ical/">#FF2D55FF</calendar-color>
<C:supported-calendar-component-set><C:comp name="VEVENT"/></C:supported-calendar-component-set></prop>
<status>HTTP/1.1 200 OK</status></propstat>
<propstat><prop><sync-token/></prop><status>HTTP/1.1 404 Not Found</status></propstat></response>
<response><href>/1/calendars/tasks/</href><propstat><prop><resourcetype><collection/><C:calendar/></resourcetype>
<displayname>Aufgaben</displayname><C:supported-calendar-component-set><C:comp name="VTODO"/>
</C:supported-calendar-component-set></prop><status>HTTP/1.1 200 OK</status></propstat></response>
</multistatus>"##;

#[test]
fn only_calendars_with_appointments_count() {
    let all = dav::calendars(Kind::Dates, LIST).unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(
        (&*all[0].name, all[0].color),
        ("Privat", Some([0xff, 0x2d, 0x55]))
    );
    assert_eq!(all[0].tag.as_deref(), Some("T1"));
    // Nothing is said about rights: then it is tried.
    assert!(all[0].writable);
    let with = |right: &str| {
        let rights = format!(
            "</C:supported-calendar-component-set><current-user-privilege-set><privilege><read/></privilege>{right}</current-user-privilege-set>"
        );
        let said = LIST.replacen("</C:supported-calendar-component-set>", &rights, 1);
        dav::calendars(Kind::Dates, &said).unwrap()[0].writable
    };
    assert!(!with(""));
    assert!(with("<privilege><write/></privilege>"));
    assert!(!with("<privilege><bind/></privilege>"));
    // An answer without sense is not an account without calendars.
    for odd in [
        "",
        "<html/>",
        "not xml",
        "<!DOCTYPE a [<!ENTITY b 'c'>]><a>&b;</a>",
    ] {
        assert_eq!(dav::calendars(Kind::Dates, odd), None);
        assert_eq!(dav::tags(odd), None);
    }
}

#[test]
fn a_changed_calendar_keeps_its_number_and_a_gone_one_its_events_not() {
    let (_dir, mut store) = store();
    let mut found = dav::calendars(Kind::Dates, LIST).unwrap();
    assert!(store.set_calendars(1, Kind::Dates, &found).unwrap());
    assert!(!store.set_calendars(1, Kind::Dates, &found).unwrap());
    let (id, tag) = store.calendar_at(1, "/1/calendars/home/").unwrap().unwrap();
    assert_eq!(tag, None);
    store.show_calendar(id, false).unwrap();
    found[0].name = "Zuhause".into();
    assert!(store.set_calendars(1, Kind::Dates, &found).unwrap());
    let kept = store.calendars().unwrap();
    assert_eq!(
        (kept[0].id, &*kept[0].name, kept[0].shown),
        (id, "Zuhause", false)
    );

    let item = |href: &str, tag: &str, start: &str| Item {
        href: href.into(),
        tag: tag.into(),
        raw: super::tests_dates::event(&format!("DTSTART:{start}\nDURATION:PT1H")),
        face: None,
    };
    let two = [
        item("a", "1", "20260601T080000Z"),
        item("b", "1", "20270601T080000Z"),
    ];
    store.keep_events(id, &two).unwrap();
    let day = |s: &str| s.parse().unwrap();
    let june = (day("2026-06-01"), day("2026-06-30"));
    // Hidden ones are not asked for.
    assert!(store.events(june.0, june.1).unwrap().is_empty());
    store.show_calendar(id, true).unwrap();
    assert_eq!(store.events(june.0, june.1).unwrap().len(), 1);
    let there = [
        ("a".to_owned(), "2".to_owned()),
        ("c".to_owned(), "1".to_owned()),
    ];
    let (new, gone) = store.compare_events(id, &there).unwrap();
    assert_eq!(
        (new, gone),
        (vec!["a".to_owned(), "c".into()], vec!["b".to_owned()])
    );
    store.keep_only_calendars(Kind::Dates, &[2]).unwrap();
    assert!(store.calendars().unwrap().is_empty());
    assert!(store.events(june.0, june.1).unwrap().is_empty());
}

#[test]
fn a_picture_stays_until_the_next_one_is_there() {
    let (_dir, mut store) = store();
    let found = dav::Found {
        href: "/card/".into(),
        name: String::new(),
        color: None,
        tag: None,
        writable: false,
    };
    store.set_calendars(1, Kind::People, &[found]).unwrap();
    let (book, _) = store.calendar_at(1, "/card/").unwrap().unwrap();
    let keep = |store: &mut crate::store::Store, face| {
        let (href, tag, raw) = ("a".into(), "1".into(), "x".into());
        let item = Item {
            href,
            tag,
            raw,
            face,
        };
        store.keep_events(book, &[item]).unwrap();
    };
    let at = |address: &str| Face::At {
        address: address.into(),
        cut: None,
    };
    let face = |store: &crate::store::Store| store.contacts().unwrap()[0].face.clone();
    keep(&mut store, Some(at("https://a.example/1")));
    let want = store.face_wanted(1).unwrap().unwrap();
    assert_eq!(
        (&*want.address, face(&store)),
        ("https://a.example/1", None)
    );
    assert!(store.face_wanted(2).unwrap().is_none());
    store.keep_face(want.contact, Some(b"old")).unwrap();
    assert!(store.face_wanted(1).unwrap().is_none());
    keep(&mut store, Some(at("https://a.example/2")));
    assert_eq!(face(&store).as_deref(), Some(&b"old"[..]));
    assert_eq!(store.face_wanted(1).unwrap().unwrap().contact, want.contact);
    keep(&mut store, Some(Face::Here(b"new".to_vec())));
    assert_eq!(face(&store).as_deref(), Some(&b"new"[..]));
    assert!(store.face_wanted(1).unwrap().is_none());
    keep(&mut store, None);
    assert_eq!(face(&store), None);
}

/// Against a server that runs only for this (`tools/mail/caldav.sh`).
#[test]
#[ignore = "needs a server of its own: tools/mail/caldav.sh"]
fn a_real_server_is_followed() {
    let at = Url::parse(&std::env::var("NIWOE_TEST_CALDAV").unwrap()).unwrap();
    let (dir, store) = store();
    let store = Mutex::new(store);
    let tell: Tell = Arc::new(|_| {});
    let with = |password: &str| Login {
        user: "erika".into(),
        password: Zeroizing::new(password.into()),
    };
    let wrong = round((1, Kind::Dates), &with("falsch"), &at, &store, &tell);
    assert_eq!(wrong, Err(crate::net::Trouble::Rejected));
    let count = || {
        round((1, Kind::Dates), &with("ge\"h:eim\\"), &at, &store, &tell).unwrap();
        let store = again(&dir);
        let year = |y: i32| chrono::NaiveDate::from_ymd_opt(y, 1, 1).unwrap();
        (
            store.calendars().unwrap().len(),
            store.events(year(2020), year(2040)).unwrap().len(),
        )
    };
    assert_eq!(count(), (2, 120));
    assert_eq!(count(), (2, 120));
    // The address book beside it, without its pictures.
    let people = || {
        let login = with("ge\"h:eim\\");
        round((1, Kind::People), &login, &at, &store, &tell).unwrap();
        again(&dir).contacts().unwrap()
    };
    assert_eq!(people().len(), 4);
    assert!(people().iter().all(|c| !c.raw.contains("PHOTO")));
    // Two have one inside. The third is with somebody who gets no password,
    // the fourth on another server of the same owner.
    assert_eq!(people().iter().filter(|c| c.face.is_some()).count(), 2);
    let wrong = portraits(1, &with("falsch"), &at, &store, &tell);
    assert_eq!(wrong, Err(crate::net::Trouble::Rejected));
    let login = with("ge\"h:eim\\");
    portraits(1, &login, &at, &store, &tell).unwrap();
    assert_eq!(people().iter().filter(|c| c.face.is_some()).count(), 3);
    assert!(again(&dir).face_wanted(1).unwrap().is_none());
    assert_eq!(count(), (3, 120));
    // The script takes one away and changes another in between.
    let change = std::env::var("NIWOE_TEST_CALDAV_CHANGE").unwrap();
    assert!(std::process::Command::new("sh")
        .args(["-c", &change])
        .status()
        .unwrap()
        .success());
    assert_eq!(count(), (3, 119));
}

/// Makes, changes and takes away appointments there.
#[test]
#[ignore = "needs a server of its own: tools/mail/caldav.sh"]
fn a_real_server_takes_what_is_written() {
    let at = Url::parse(&std::env::var("NIWOE_TEST_CALDAV").unwrap()).unwrap();
    // Two programs of the same user.
    let desks = [store(), store()].map(|(dir, store)| (dir, Mutex::new(store)));
    let tell: Tell = Arc::new(|_| {});
    let login = Login {
        user: "erika".into(),
        password: Zeroizing::new("ge\"h:eim\\".into()),
    };
    let look = |who: usize| {
        let store = &desks[who].1;
        round((1, Kind::Dates), &login, &at, store, &tell).unwrap();
        let calendars = store.lock().unwrap().calendars().unwrap();
        let named = calendars.iter().find(|c| c.name == "Schreiben").unwrap();
        assert!(named.writable);
        named.id
    };
    let kept = |who: usize| {
        let store = desks[who].1.lock().unwrap();
        let day = |s: &str| s.parse().unwrap();
        let days = (day("2031-01-01"), day("2031-02-28"));
        let all = store.events(days.0, days.1).unwrap();
        let all = all
            .iter()
            .flat_map(|(e, c, raw)| dates::happenings((*e, *c), raw, dates::here(), days));
        let mut all: Vec<_> = all.collect();
        dates::in_order(&mut all);
        all
    };
    let calendar = look(0);
    let run = |who: usize, job: &Job| {
        there(
            &login,
            &at,
            &desks[who].1,
            (calendar, job),
            chrono::Utc::now(),
        )
    };
    let plan = super::tests_change::plan("2031-01-14T09:30:00", "2031-01-14T10:00:00");
    let new = Job::New {
        calendar,
        name: crate::token::token().unwrap(),
        plan: plan.clone(),
    };
    assert_eq!(run(0, &new), Ok(()));
    // The answer got lost, and the user says it once more.
    assert_eq!(run(0, &new), Ok(()));
    let here = kept(0);
    assert_eq!((here.len(), &*here[0].title), (1, "Zahnarzt; oben, links"));
    assert_eq!((here[0].start, here[0].end), (plan.start, plan.end));
    assert_eq!(look(1), calendar);
    assert_eq!(kept(1)[0].notes, plan.notes);

    // One moves it, the other gives it another place: both stay.
    let change = |who: usize, plan: &Plan, before: &Plan| {
        let (before, plan) = (before.clone(), plan.clone());
        let event = kept(who)[0].event;
        run(
            who,
            &Job::Change {
                event,
                before,
                plan,
            },
        )
    };
    let mut moved = plan.clone();
    (moved.start, moved.end) = (
        "2031-01-15T09:30:00".parse().unwrap(),
        "2031-01-15T11:00:00".parse().unwrap(),
    );
    assert_eq!(change(0, &moved, &plan), Ok(()));
    let mut elsewhere = plan.clone();
    elsewhere.place = "Praxis".into();
    assert_eq!(change(1, &elsewhere, &plan), Ok(()));
    let both = &kept(1)[0];
    assert_eq!((both.start, &*both.place), (moved.start, "Praxis"));
    // Both change the same: the second one is told, and sees the first.
    let mut other = plan.clone();
    other.place = "Zuhause".into();
    assert_eq!(change(0, &other, &plan), Err(NotDone::Elsewhere));
    assert_eq!(kept(0)[0].place, "Praxis");

    let away = |who: usize| Job::Delete {
        event: kept(who)[0].event,
        only: None,
    };
    assert_eq!(run(0, &away(0)), Ok(()));
    assert!(kept(0).is_empty());
    // It is gone already, that is what was wanted.
    assert_eq!(run(1, &away(1)), Ok(()));
    assert!(kept(1).is_empty());

    // One time of a series.
    let mut daily = plan;
    daily.every = Some(Every::Day);
    let series = Job::New {
        calendar,
        name: crate::token::token().unwrap(),
        plan: daily,
    };
    assert_eq!(run(0, &series), Ok(()));
    let before = kept(0);
    let only = Job::Delete {
        event: before[2].event,
        only: Some(before[2].start),
    };
    assert_eq!(run(0, &only), Ok(()));
    let after = kept(0);
    assert_eq!(after.len(), before.len() - 1);
    assert!(after.iter().all(|h| h.start != before[2].start));
    assert_eq!(run(0, &away(0)), Ok(()));
    look(1);
    assert!(kept(1).is_empty());
}
