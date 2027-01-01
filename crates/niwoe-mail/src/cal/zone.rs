//! A time zone told in words of its own. An appointment names one, and the
//! text has to say what that is (RFC 5545, 3.6.5), for who does not know it.

use chrono::{DateTime, Datelike, Days, NaiveDate, NaiveDateTime, Offset, TimeDelta, TimeZone};
use chrono_tz::{OffsetComponents, OffsetName, Tz};

/// So many years are looked at before the clocks are said to change by a rule.
const YEARS: i32 = 6;
/// So many are told one by one where there is none.
const ONE_BY_ONE: i32 = 10;

/// The clocks are put forward or back.
struct Change {
    /// What they show at that moment, before.
    at: NaiveDateTime,
    from: i32,
    to: i32,
    summer: bool,
    name: String,
}

fn offset(zone: Tz, at: NaiveDateTime) -> i32 {
    let there = zone.offset_from_utc_datetime(&at);
    there.fix().local_minus_utc()
}

/// Every change in a year of UTC, in order.
fn changes(zone: Tz, year: i32) -> Vec<Change> {
    let first = NaiveDate::from_ymd_opt(year, 1, 1).and_then(|d| d.and_hms_opt(0, 0, 0));
    let Some(first) = first else {
        return Vec::new();
    };
    let mut all = Vec::new();
    let mut before = first;
    while before.year() == year {
        let next = before + TimeDelta::days(1);
        let (from, to) = (offset(zone, before), offset(zone, next));
        if from != to {
            let (mut low, mut high) = (0, 24 * 60);
            while high - low > 1 {
                let middle = (low + high) / 2;
                match offset(zone, before + TimeDelta::minutes(middle)) == from {
                    true => low = middle,
                    false => high = middle,
                }
            }
            let at = before + TimeDelta::minutes(high);
            let there = zone.offset_from_utc_datetime(&at);
            all.push(Change {
                at: at + TimeDelta::seconds(from.into()),
                from,
                to,
                summer: !there.dst_offset().is_zero(),
                name: there.abbreviation().unwrap_or_default().to_owned(),
            });
        }
        before = next;
    }
    all
}

/// "-1SU" for the last Sunday of a month, "2SU" for the second.
fn weekday(day: NaiveDate, last: bool) -> String {
    let word = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];
    let word = word[day.weekday().num_days_from_monday() as usize];
    match last {
        true => format!("-1{word}"),
        false => format!("{}{word}", (day.day() - 1) / 7 + 1),
    }
}

/// The day of a month the clocks change on every year, from `year` on.
fn rule(zone: Tz, year: i32, which: usize) -> Option<String> {
    let all: Vec<Change> = (year..year + YEARS)
        .map(|y| {
            let mut all = changes(zone, y);
            (which < all.len()).then(|| all.swap_remove(which))
        })
        .collect::<Option<_>>()?;
    let one = all.first()?;
    let same = |c: &Change| {
        (c.at.month(), c.at.time(), c.from, c.to)
            == (one.at.month(), one.at.time(), one.from, one.to)
    };
    if !all.iter().all(same) {
        return None;
    }
    let is_last = |c: &Change| (c.at.date() + Days::new(7)).month() != c.at.month();
    let last = all.iter().all(is_last);
    let day = weekday(one.at.date(), last);
    let fits = all.iter().all(|c| weekday(c.at.date(), last) == day);
    let month = one.at.month();
    fits.then(|| format!("RRULE:FREQ=YEARLY;BYMONTH={month};BYDAY={day}"))
}

fn hours(seconds: i32) -> String {
    let sign = if seconds < 0 { '-' } else { '+' };
    let minutes = seconds.abs() / 60;
    format!("{sign}{:02}{:02}", minutes / 60, minutes % 60)
}

fn told(change: &Change, rule: Option<String>) -> Vec<String> {
    let kind = if change.summer {
        "DAYLIGHT"
    } else {
        "STANDARD"
    };
    let mut out = vec![
        format!("BEGIN:{kind}"),
        format!("DTSTART:{}", change.at.format("%Y%m%dT%H%M%S")),
        format!("TZOFFSETFROM:{}", hours(change.from)),
        format!("TZOFFSETTO:{}", hours(change.to)),
    ];
    if change.name.bytes().all(|b| b.is_ascii_alphabetic()) && !change.name.is_empty() {
        out.push(format!("TZNAME:{}", change.name));
    }
    out.extend(rule);
    out.push(format!("END:{kind}"));
    out
}

/// The zone for something from `start` on.
pub fn told_from(zone: Tz, start: NaiveDate) -> Vec<String> {
    let mut out = vec![
        "BEGIN:VTIMEZONE".to_owned(),
        format!("TZID:{}", zone.name()),
    ];
    // It has to begin before the appointment does.
    let year = start.year() - 1;
    let now = changes(zone, year);
    let rules: Option<Vec<String>> = (0..now.len()).map(|i| rule(zone, year, i)).collect();
    match rules.filter(|_| !now.is_empty()) {
        Some(rules) => {
            for (change, rule) in now.iter().zip(rules) {
                out.extend(told(change, Some(rule)));
            }
        }
        None => {
            let begin = NaiveDate::from_ymd_opt(year, 1, 1).unwrap_or(start);
            let at = begin.and_time(chrono::NaiveTime::MIN);
            let there: DateTime<Tz> = zone.from_utc_datetime(&at);
            let own = offset(zone, at);
            out.extend(told(
                &Change {
                    at,
                    from: own,
                    to: own,
                    summer: false,
                    name: there.offset().abbreviation().unwrap_or_default().to_owned(),
                },
                None,
            ));
            for change in (year..year + ONE_BY_ONE).flat_map(|y| changes(zone, y)) {
                out.extend(told(&change, None));
            }
        }
    }
    out.push("END:VTIMEZONE".to_owned());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn from(zone: Tz) -> String {
        told_from(zone, "2027-01-14".parse().unwrap()).join("\n")
    }

    #[test]
    fn europe_changes_on_the_last_sunday_and_america_on_the_second() {
        let berlin = from(chrono_tz::Europe::Berlin);
        assert_eq!(
            berlin,
            "BEGIN:VTIMEZONE\nTZID:Europe/Berlin\n\
             BEGIN:DAYLIGHT\nDTSTART:20260329T020000\nTZOFFSETFROM:+0100\nTZOFFSETTO:+0200\n\
             TZNAME:CEST\nRRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU\nEND:DAYLIGHT\n\
             BEGIN:STANDARD\nDTSTART:20261025T030000\nTZOFFSETFROM:+0200\nTZOFFSETTO:+0100\n\
             TZNAME:CET\nRRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU\nEND:STANDARD\n\
             END:VTIMEZONE"
        );
        let york = from(chrono_tz::America::New_York);
        assert!(york.contains("BYMONTH=3;BYDAY=2SU") && york.contains("BYMONTH=11;BYDAY=1SU"));
    }

    #[test]
    fn a_zone_without_a_rule_is_told_as_it_is() {
        let tokyo = from(chrono_tz::Asia::Tokyo);
        assert_eq!(tokyo.matches("BEGIN:STANDARD").count(), 1);
        assert!(tokyo.contains("TZOFFSETTO:+0900") && !tokyo.contains("RRULE"));
        // By the moon.
        let morocco = from(chrono_tz::Africa::Casablanca);
        assert!(morocco.matches("BEGIN:").count() > 10 && !morocco.contains("RRULE"));
    }
}
