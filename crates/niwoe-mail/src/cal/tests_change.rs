//! Appointments of other programs, and what is left of them after a change.

use chrono::{DateTime, NaiveDateTime, Utc};
use chrono_tz::Europe::Berlin;

use super::change::{changed, new, without, Every, Plan};
use super::dates::{happenings, Happening};
use super::tests_dates::whole;

pub fn plan(start: &str, end: &str) -> Plan {
    Plan {
        title: "Zahnarzt; oben, links".into(),
        place: "Hauptstraße 1".into(),
        notes: "Karte mit\nEND:VEVENT\\n".into(),
        start: at(start),
        end: at(end),
        whole_day: false,
        every: None,
    }
}

fn at(text: &str) -> NaiveDateTime {
    text.parse().unwrap()
}

fn now() -> DateTime<Utc> {
    "2027-01-01T08:00:00Z".parse().unwrap()
}

fn read(raw: &str) -> Vec<Happening> {
    let days = ("2020-01-01".parse().unwrap(), "2027-12-31".parse().unwrap());
    let here = calcard::common::timezone::Tz::Tz(Berlin);
    let mut all = happenings((1, 1), raw, here, days);
    all.sort_by_key(|h| h.start);
    all
}

fn of(h: &Happening) -> Plan {
    Plan {
        title: h.title.clone(),
        place: h.place.clone(),
        notes: h.notes.clone(),
        start: h.start,
        end: h.end,
        whole_day: h.whole_day,
        every: None,
    }
}

#[test]
fn a_new_one_is_read_as_it_was_written() {
    for (start, end) in [
        ("2027-01-14T09:30:00", "2027-01-14T10:00:00"),
        ("2027-07-14T23:30:00", "2027-07-15T01:00:00"),
    ] {
        let plan = plan(start, end);
        let raw = new("name", &plan, Berlin, now());
        let all = read(&raw);
        assert_eq!(all.len(), 1);
        assert_eq!(of(&all[0]), plan);
        assert!(!all[0].repeats && super::dates::span(&raw).unwrap().1.is_some());
        assert!(raw.contains("TZID:Europe/Berlin\r\n") && raw.contains("UID:name\r\n"));
    }
    let mut days = plan("2027-03-27T00:00:00", "2027-03-30T00:00:00");
    days.whole_day = true;
    let raw = new("name", &days, Berlin, now());
    assert_eq!(of(&read(&raw)[0]), days);
    assert!(raw.contains("DTEND;VALUE=DATE:20270330") && !raw.contains("VTIMEZONE"));
    let mut weekly = plan("2027-03-20T09:00:00", "2027-03-20T10:00:00");
    weekly.every = Some(Every::Week);
    let all = read(&new("name", &weekly, Berlin, now()));
    // Also once the clocks have changed.
    assert_eq!(all[2].start, at("2027-04-03T09:00:00"));
    assert!(all.len() > 30 && all[0].repeats);
}

/// What iCloud has: a place on the map, a reminder, a version.
fn theirs() -> String {
    whole(
        "BEGIN:VEVENT\nUID:a\nSEQUENCE:4\nSUMMARY:Alt\nLOCATION:Hof\nDTSTART;TZID=America/New_York:20270114T090000\n\
         DURATION:PT1H\nX-APPLE-STRUCTURED-LOCATION;VALUE=URI;X-TITLE=\"Hof: 1\":geo:1,2\nDESCRIPTION:Mein Text\n\
         BEGIN:VALARM\nACTION:DISPLAY\nDESCRIPTION:Gleich\nTRIGGER:-PT15M\nEND:VALARM\nX-UNKNOWN:bleibt\nEND:VEVENT\n",
    )
}

#[test]
fn only_what_is_another_is_changed() {
    let raw = theirs();
    let before = of(&read(&raw)[0]);
    let mut plan = before.clone();
    plan.title = "Neu".into();
    let now_it_is = changed(&raw, (&before, &plan), Berlin, now()).unwrap();
    let lines = |s: &str| s.lines().map(str::to_owned).collect::<Vec<_>>();
    let gone: Vec<_> = lines(&raw)
        .into_iter()
        .filter(|l| !lines(&now_it_is).contains(l))
        .collect();
    assert_eq!(gone, ["SEQUENCE:4", "SUMMARY:Alt"]);
    assert!(now_it_is.contains("SEQUENCE:5\r\n"));
    // A new time, and where it is: the map would show the old place.
    plan.start = at("2027-02-01T08:00:00");
    plan.end = at("2027-02-01T08:30:00");
    plan.place = String::new();
    let moved = changed(&raw, (&before, &plan), Berlin, now()).unwrap();
    assert_eq!(of(&read(&moved)[0]), plan);
    assert!(!moved.contains("DURATION") && !moved.contains("geo:"));
    assert!(moved.contains("TRIGGER:-PT15M") && moved.contains("X-UNKNOWN:bleibt"));
    assert!(moved.contains("BEGIN:VTIMEZONE\r\nTZID:Europe/Berlin"));
    // It is that already: the answer to the first try got lost.
    let once_more = changed(&moved, (&before, &plan), Berlin, now()).unwrap();
    assert_eq!(of(&read(&once_more)[0]), plan);
    assert_eq!(once_more.matches("BEGIN:VTIMEZONE").count(), 1);
}

#[test]
fn what_somebody_else_changed_is_not_written_over() {
    let before = of(&read(&theirs())[0]);
    let other = theirs().replace("SUMMARY:Alt", "SUMMARY:Anders");
    let mut plan = before.clone();
    plan.title = "Neu".into();
    assert_eq!(changed(&other, (&before, &plan), Berlin, now()), None);
    let later = theirs().replace("20270114T09", "20270114T11");
    let mut plan = before.clone();
    plan.start = at("2027-01-14T10:00:00");
    assert_eq!(changed(&later, (&before, &plan), Berlin, now()), None);
    assert_eq!(changed("odd", (&before, &plan), Berlin, now()), None);
}

const SERIES: &str = "BEGIN:VEVENT\nUID:a\nSUMMARY:Sport\nDTSTART;TZID=America/New_York:20270301T090000\n\
     DURATION:PT1H\nRRULE:FREQ=WEEKLY;COUNT=5\nEXDATE;TZID=America/New_York:20270308T090000\nEND:VEVENT\n\
     BEGIN:VEVENT\nUID:a\nSUMMARY:Kino\nRECURRENCE-ID;TZID=America/New_York:20270315T090000\n\
     DTSTART;TZID=America/New_York:20270316T090000\nDURATION:PT1H\nEND:VEVENT\n";

#[test]
fn one_time_of_a_series_goes_and_the_others_stay() {
    let days = |raw: &str| {
        let all = read(raw);
        let all = all.iter().map(|h| h.start.format("%m%d").to_string());
        all.collect::<Vec<_>>().join(" ")
    };
    let raw = whole(SERIES);
    assert_eq!(days(&raw), "0301 0316 0322 0329");
    let all = read(&raw);
    let left = |n: usize| days(&without(&raw, all[n].start, Berlin, now()).unwrap());
    assert_eq!(left(0), "0316 0322 0329");
    // The one that was moved does not come back at its old time.
    assert_eq!(left(1), "0301 0322 0329");
    assert_eq!(left(2), "0301 0316 0329");
    assert_eq!(
        without(&raw, at("2027-03-02T00:00:00"), Berlin, now()),
        None
    );
    for start in [
        "DTSTART;VALUE=DATE:20270301",
        "DTSTART:20270301T080000Z",
        "DTSTART:20270301T080000",
    ] {
        let raw = whole(&format!(
            "BEGIN:VEVENT\nUID:a\n{start}\nRRULE:FREQ=DAILY;COUNT=3\nEND:VEVENT\n"
        ));
        let second = read(&raw)[1].start;
        assert_eq!(
            days(&without(&raw, second, Berlin, now()).unwrap()),
            "0301 0303"
        );
    }
}

#[test]
fn a_new_name_is_for_the_whole_series_but_not_for_one_with_its_own() {
    let raw = whole(SERIES);
    let before = of(&read(&raw)[0]);
    let mut plan = before.clone();
    plan.title = "Turnen".into();
    let now_it_is = changed(&raw, (&before, &plan), Berlin, now()).unwrap();
    let titles: Vec<_> = read(&now_it_is).into_iter().map(|h| h.title).collect();
    assert_eq!(titles, ["Turnen", "Kino", "Turnen", "Turnen"]);
    plan.start = at("2027-03-01T16:00:00");
    assert_eq!(changed(&raw, (&before, &plan), Berlin, now()), None);
}

#[test]
fn a_long_text_keeps_the_end_that_does_not_show() {
    let long = "x".repeat(5_000);
    let raw = theirs().replace("Mein Text", &long);
    let before = of(&read(&raw)[0]);
    let mut plan = before.clone();
    plan.notes = format!("Neu {}", before.notes);
    let now_it_is = changed(&raw, (&before, &plan), Berlin, now()).unwrap();
    let whole = now_it_is.replace("\r\n ", "");
    assert!(whole.contains(&format!("DESCRIPTION:Neu {long}\r\n")));
}
