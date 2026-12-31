//! What servers say, and one real server (`tools/mail/caldav.sh`).

use std::sync::{Arc, Mutex};

use url::Url;
use zeroize::Zeroizing;

use super::dav::{self, Item};
use super::http::Login;
use super::sync::{round, Tell};
use super::Kind;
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
    assert_eq!(count(), (1, 120));
    assert_eq!(count(), (1, 120));
    // The address book beside it, without its pictures.
    let people = || {
        let login = with("ge\"h:eim\\");
        round((1, Kind::People), &login, &at, &store, &tell).unwrap();
        again(&dir).contacts().unwrap()
    };
    assert_eq!(people().len(), 3);
    assert!(people().iter().all(|(_, _, raw)| !raw.contains("PHOTO")));
    assert_eq!(count(), (2, 120));
    // The script takes one away and changes another in between.
    let change = std::env::var("NIWOE_TEST_CALDAV_CHANGE").unwrap();
    assert!(std::process::Command::new("sh")
        .args(["-c", &change])
        .status()
        .unwrap()
        .success());
    assert_eq!(count(), (2, 119));
}
