//! The cases calendars go wrong with. Berlin: +1, from 29 March 2026 +2.

use calcard::common::timezone::Tz;
use chrono::NaiveDate;

use super::dates::{happenings, span, Happening};

const BERLIN: Tz = Tz::Tz(chrono_tz::Europe::Berlin);

pub fn event(lines: &str) -> String {
    let body =
        format!("BEGIN:VEVENT\nUID:a\nDTSTAMP:20260101T000000Z\nSUMMARY:T\n{lines}\nEND:VEVENT\n");
    whole(&body)
}

pub fn whole(body: &str) -> String {
    let all = format!("BEGIN:VCALENDAR\nVERSION:2.0\nPRODID:x\n{body}END:VCALENDAR\n");
    all.replace('\n', "\r\n")
}

fn day(text: &str) -> NaiveDate {
    text.parse().unwrap()
}

fn all(raw: &str, from: &str, to: &str) -> Vec<Happening> {
    let mut all = happenings((1, 1), raw, BERLIN, (day(from), day(to)));
    all.sort_by_key(|h| h.start);
    all
}

fn starts(lines: &str, from: &str, to: &str) -> Vec<String> {
    let told = |h: Happening| h.start.format("%m-%d %H:%M").to_string();
    all(&event(lines), from, to).into_iter().map(told).collect()
}

#[test]
fn a_series_stays_at_its_hour_when_the_clocks_change() {
    let lines = "DTSTART;TZID=Europe/Berlin:20260320T090000\nDURATION:PT1H\nRRULE:FREQ=WEEKLY";
    let found = starts(lines, "2026-03-20", "2026-04-04");
    assert_eq!(found, ["03-20 09:00", "03-27 09:00", "04-03 09:00"]);
}

#[test]
fn a_series_told_in_utc_is_not_an_hour_off() {
    let found = |start: &str| {
        let lines = format!("{start}\nDURATION:PT1H\nRRULE:FREQ=WEEKLY;COUNT=3");
        starts(&lines, "2026-03-01", "2026-04-30")
    };
    let right = ["03-20 09:00", "03-27 09:00", "04-03 10:00"];
    assert_eq!(found("DTSTART:20260320T080000Z"), right);
    assert_eq!(found("DTSTART;TZID=UTC:20260320T080000"), right);
    assert_eq!(found("DTSTART;TZID=Etc/UTC:20260320T080000"), right);
}

#[test]
fn a_series_has_its_last_day() {
    let found = |until: &str| {
        let lines = format!(
            "DTSTART;TZID=Europe/Berlin:20260601T090000\nDURATION:PT1H\nRRULE:FREQ=DAILY;UNTIL={until}"
        );
        starts(&lines, "2026-05-01", "2026-07-01").len()
    };
    assert_eq!(found("20260603T070000Z"), 3);
    assert_eq!(found("20260603T065900Z"), 2);
    let whole = "DTSTART;VALUE=DATE:20260601\nRRULE:FREQ=DAILY;UNTIL=20260603";
    assert_eq!(starts(whole, "2026-05-01", "2026-07-01").len(), 3);
}

#[test]
fn one_that_was_moved_or_left_out_is_not_there_twice() {
    let raw = whole(
        "BEGIN:VEVENT\nUID:a\nSUMMARY:Alt\nDTSTART;TZID=Europe/Berlin:20260601T090000\nDURATION:PT1H\n\
         RRULE:FREQ=DAILY;COUNT=4\nEXDATE:20260603T070000Z\nEND:VEVENT\n\
         BEGIN:VEVENT\nUID:a\nSUMMARY:Neu\nRECURRENCE-ID:20260602T070000Z\nDTSTART:20260602T130000Z\n\
         DURATION:PT1H\nEND:VEVENT\n",
    );
    let found = all(&raw, "2026-06-01", "2026-06-30");
    let told: Vec<_> = found
        .iter()
        .map(|h| format!("{} {}", h.start.format("%d %H:%M"), h.title))
        .collect();
    assert_eq!(told, ["01 09:00 Alt", "02 15:00 Neu", "04 09:00 Alt"]);
    assert!(found.iter().all(|h| h.repeats));
    // Each has a version of its own.
    let raw = raw.replace("SUMMARY:Neu", "SEQUENCE:3\r\nSUMMARY:Neu");
    assert_eq!(all(&raw, "2026-06-01", "2026-06-30"), found);
}

#[test]
fn zones_of_outlook_and_ones_that_come_along_are_known() {
    let lines = "DTSTART;TZID=W. Europe Standard Time:20260720T090000\nDURATION:PT1H";
    assert_eq!(starts(lines, "2026-07-20", "2026-07-20"), ["07-20 09:00"]);
    let lines = "DTSTART;TZID=America/New_York:20260720T090000\nDURATION:PT1H";
    assert_eq!(starts(lines, "2026-07-20", "2026-07-20"), ["07-20 15:00"]);
}

#[test]
fn whole_days_are_days_wherever_one_is() {
    let raw = event("DTSTART;VALUE=DATE:20261230\nDTEND;VALUE=DATE:20270102");
    let found = all(&raw, "2026-12-01", "2027-01-31");
    assert_eq!(found.len(), 1);
    let h = &found[0];
    assert!(h.whole_day && h.is_on(day("2026-12-30")) && h.is_on(day("2027-01-01")));
    assert!(!h.is_on(day("2027-01-02")) && !h.is_on(day("2026-12-29")));
    // Over at midnight: not on the day after.
    assert!(all(&raw, "2027-01-02", "2027-01-31").is_empty());
    let leap = "DTSTART;VALUE=DATE:19800229\nRRULE:FREQ=YEARLY";
    assert_eq!(starts(leap, "2027-01-01", "2028-12-31"), ["02-29 00:00"]);
}

#[test]
fn an_hour_the_clocks_show_twice_or_never_is_not_lost() {
    let at = |time: &str| format!("DTSTART;TZID=Europe/Berlin:{time}\nDURATION:PT1H");
    let twice = starts(&at("20261025T023000"), "2026-10-25", "2026-10-25");
    assert_eq!(twice, ["10-25 02:30"]);
    let never = starts(&at("20260329T023000"), "2026-03-29", "2026-03-29");
    assert_eq!(never, ["03-29 03:30"]);
}

#[test]
fn without_an_end_it_is_a_moment() {
    let raw = event("DTSTART:20260601T080000Z");
    let found = all(&raw, "2026-06-01", "2026-06-01");
    assert_eq!(found[0].start, found[0].end);
    assert!(found[0].is_on(day("2026-06-01")));
}

#[test]
fn the_database_knows_where_to_look() {
    let of = |lines: &str| span(&event(lines)).unwrap();
    let one = of("DTSTART:20260601T080000Z\nDURATION:PT1H");
    assert_eq!(one, (day("2026-05-31"), Some(day("2026-06-02"))));
    assert_eq!(of("DTSTART:20260601T080000Z\nRRULE:FREQ=DAILY").1, None);
    let until = of("DTSTART:20260601T080000Z\nRRULE:FREQ=DAILY;COUNT=3");
    assert_eq!(until.1, Some(day("2026-06-04")));
    assert_eq!(span("no calendar"), None);
    assert_eq!(
        span(&whole("BEGIN:VTODO\nDUE:20260601T080000Z\nEND:VTODO\n")),
        None
    );
}

#[test]
fn nothing_made_up_takes_long_or_brings_hidden_letters() {
    let begun = std::time::Instant::now();
    for rule in [
        "SECONDLY",
        "YEARLY;BYMONTH=2;BYMONTHDAY=31",
        "MINUTELY;INTERVAL=0",
    ] {
        let lines = format!("DTSTART:20200101T000000Z\nRRULE:FREQ={rule}");
        let found = all(&event(&lines), "2026-01-01", "2026-01-31");
        assert!(found.len() <= 50_000);
        span(&event(&lines));
    }
    for odd in ["DTSTART:99999999T999999", "DTSTART:", "RRULE:FREQ=;;="] {
        assert!(all(&event(odd), "2026-01-01", "2026-01-31").is_empty());
    }
    assert!(begun.elapsed().as_secs() < 5);
    let raw = event("DTSTART:20260601T080000Z\nLOCATION:a\u{202e}b\\nc");
    assert_eq!(all(&raw, "2026-06-01", "2026-06-01")[0].place, "ab c");
}
