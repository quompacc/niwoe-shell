//! What the user wants of an appointment becomes its text: a new one, or the
//! one there is with other words and times. Who is invited, what reminds of
//! it and all that is not known here stays as it was.

use calcard::common::timezone::Tz as Zone;
use chrono::{DateTime, NaiveDateTime, TimeZone, Utc};
use chrono_tz::Tz;

use super::dates::{self, MOST_NOTES, MOST_TITLE};
use super::lines::{escaped, unescaped, value, Lines};
use super::zone;
use crate::clean::{clean_lines, clean_text};

/// How often something takes place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Every {
    Day,
    Week,
    Month,
    Year,
}

/// An appointment as the user writes it down, in the time of this place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub title: String,
    pub place: String,
    pub notes: String,
    pub start: NaiveDateTime,
    /// The first moment it is over: of whole days the midnight after.
    pub end: NaiveDateTime,
    pub whole_day: bool,
    /// Only asked for with a new one.
    pub every: Option<Every>,
}

/// What is to be done at the provider.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Job {
    /// Into this calendar.
    New {
        calendar: i64,
        name: String,
        plan: Plan,
    },
    /// Only what is another now than `before` is changed.
    Change {
        event: i64,
        before: Plan,
        plan: Plan,
    },
    /// All of it, or the one time of a series that begins then.
    Delete {
        event: i64,
        only: Option<NaiveDateTime>,
    },
}

const EVENT: &str = "VEVENT";
/// One time of a series that is another than the series says.
const MOVED: &str = "RECURRENCE-ID";
const AT: &str = "%Y%m%dT%H%M%S";
const AT_UTC: &str = "%Y%m%dT%H%M%SZ";

fn stamp(now: DateTime<Utc>) -> String {
    now.format(AT_UTC).to_string()
}

/// "DTSTART;TZID=Europe/Berlin:20270114T093000".
fn moment(name: &str, at: NaiveDateTime, whole_day: bool, zone: Tz) -> String {
    match whole_day {
        true => format!("{name};VALUE=DATE:{}", at.format("%Y%m%d")),
        false if zone == Tz::UTC => format!("{name}:{}", at.format(AT_UTC)),
        false => format!("{name};TZID={}:{}", zone.name(), at.format(AT)),
    }
}

fn times(plan: &Plan, zone: Tz) -> [String; 2] {
    let of = |name, at| moment(name, at, plan.whole_day, zone);
    [of("DTSTART", plan.start), of("DTEND", plan.end)]
}

fn needs_zone(plan: &Plan, zone: Tz) -> bool {
    !plan.whole_day && zone != Tz::UTC
}

fn words(name: &str, text: &str) -> Vec<String> {
    let line = format!("{name}:{}", escaped(text));
    (!text.is_empty()).then_some(line).into_iter().collect()
}

/// The text of a new one. `name`: what it is called for all time.
pub fn new(name: &str, plan: &Plan, zone: Tz, now: DateTime<Utc>) -> String {
    let mut all: Vec<String> = [
        "BEGIN:VCALENDAR",
        "VERSION:2.0",
        "PRODID:-//NIWOE//NIWOE Mail//EN",
        "CALSCALE:GREGORIAN",
    ]
    .map(String::from)
    .into();
    if needs_zone(plan, zone) {
        all.extend(zone::told_from(zone, plan.start.date()));
    }
    let now = stamp(now);
    all.extend([
        "BEGIN:VEVENT".into(),
        format!("UID:{name}"),
        format!("DTSTAMP:{now}"),
        format!("CREATED:{now}"),
        "SEQUENCE:0".into(),
    ]);
    all.extend(times(plan, zone));
    let every = plan.every.map(|every| match every {
        Every::Day => "DAILY",
        Every::Week => "WEEKLY",
        Every::Month => "MONTHLY",
        Every::Year => "YEARLY",
    });
    all.extend(every.map(|word| format!("RRULE:FREQ={word}")));
    all.extend(words("SUMMARY", &plan.title));
    all.extend(words("LOCATION", &plan.place));
    all.extend(words("DESCRIPTION", &plan.notes));
    all.extend(["END:VEVENT".into(), "END:VCALENDAR".into()]);
    Lines::from(all).written()
}

/// What a text is now, if it was `before` until now, or is that already.
/// One that was too long to show keeps its end.
fn instead(old: &str, (before, now): (&str, &str), notes: bool) -> Option<String> {
    let shows = match notes {
        true => clean_lines(old, MOST_NOTES).trim().to_owned(),
        false => clean_text(old, MOST_TITLE),
    };
    if shows != before && shows != now {
        return None;
    }
    if !notes {
        return Some(now.to_owned());
    }
    let rest = clean_lines(old, usize::MAX);
    let rest: String = rest.chars().skip(MOST_NOTES).collect();
    Some(format!("{now}{rest}"))
}

/// The text with what is another in `plan` than in `before`. `None` when
/// somebody else changed the same meanwhile.
pub fn changed(
    raw: &str,
    (before, plan): (&Plan, &Plan),
    zone: Tz,
    now: DateTime<Utc>,
) -> Option<String> {
    let mut lines = Lines::read(raw);
    let count = lines.parts(EVENT).len();
    let moved =
        (plan.start, plan.end, plan.whole_day) != (before.start, before.end, before.whole_day);
    if count == 0 || (moved && count > 1) {
        return None;
    }
    let texts = [
        ("SUMMARY", &before.title, &plan.title, &[][..]),
        // Where it is on the map is that of the old place.
        (
            "LOCATION",
            &before.place,
            &plan.place,
            &["X-APPLE-STRUCTURED-LOCATION", "GEO"][..],
        ),
        (
            "DESCRIPTION",
            &before.notes,
            &plan.notes,
            &["X-ALT-DESC"][..],
        ),
    ];
    let mut done = vec![false; count];
    for (name, before, now, with) in texts {
        if before == now {
            continue;
        }
        let mut found = false;
        for (n, done) in done.iter_mut().enumerate() {
            let part = lines.parts(EVENT)[n].clone();
            let old = unescaped(lines.get(&part, name).map_or("", value));
            let notes = name == "DESCRIPTION";
            if let Some(text) = instead(&old, (before, now), notes) {
                let names = [&[name], with].concat();
                lines.set((EVENT, n), &names, words(name, &text));
                (*done, found) = (true, true);
            }
        }
        // Somebody else gave it another one meanwhile.
        if !found {
            return None;
        }
    }
    if moved {
        let part = lines.parts(EVENT)[0].clone();
        let series = ["RRULE", "RDATE"].iter().any(|n| lines.has(&part, n));
        let is = dates::only_time(raw, Zone::Tz(zone))?;
        let known = [before, plan].map(|p| (p.start, p.end, p.whole_day));
        if series || !known.contains(&is) {
            return None;
        }
        let [start, end] = times(plan, zone);
        lines.set((EVENT, 0), &["DTEND", "DURATION"], vec![end]);
        lines.set((EVENT, 0), &["DTSTART"], vec![start]);
        if needs_zone(plan, zone) && !knows(&lines, zone) {
            let told = zone::told_from(zone, plan.start.date());
            lines.put_before(EVENT, told);
        }
        done[0] = true;
    }
    for n in (0..count).filter(|n| done[*n]) {
        touched(&mut lines, n, now);
    }
    Some(lines.written())
}

fn knows(lines: &Lines, zone: Tz) -> bool {
    let parts = lines.parts("VTIMEZONE");
    let mut names = parts.iter().filter_map(|p| lines.get(p, "TZID"));
    names.any(|line| value(line) == zone.name())
}

/// Says that an appointment is a newer version now.
fn touched(lines: &mut Lines, n: usize, now: DateTime<Utc>) {
    let part = lines.parts(EVENT)[n].clone();
    let version = lines.get(&part, "SEQUENCE").map_or("0", value);
    let version = version.trim().parse::<u32>().unwrap_or(0).saturating_add(1);
    let now = stamp(now);
    for (name, value) in [
        ("SEQUENCE", version.to_string()),
        ("DTSTAMP", now.clone()),
        ("LAST-MODIFIED", now),
    ] {
        lines.set((EVENT, n), &[name], vec![format!("{name}:{value}")]);
    }
}

/// The text of a series without the one time that begins at `start`.
pub fn without(raw: &str, start: NaiveDateTime, here: Tz, now: DateTime<Utc>) -> Option<String> {
    let mut lines = Lines::read(raw);
    let (which, zone) = dates::part_at(raw, start, Zone::Tz(here))?;
    let own = lines.parts(EVENT).get(which)?.clone();
    // One that was moved is left out at the time it was to be.
    let gone = match lines.get(&own, MOVED) {
        Some(line) if line.to_ascii_uppercase().contains(";RANGE=") => return None,
        Some(line) => {
            let line = format!("EXDATE{}", &line[MOVED.len()..]);
            lines.drop_part(EVENT, which);
            line
        }
        None => left_out(lines.get(&own, "DTSTART")?, start, (here, zone))?,
    };
    let mut parts = lines.parts(EVENT).into_iter();
    let main = parts.position(|p| !lines.has(&p, MOVED))?;
    // There may be others that are left out: they stay.
    lines.set((EVENT, main), &[], vec![gone]);
    touched(&mut lines, main, now);
    Some(lines.written())
}

/// The line that leaves out `start`, told the way the series begins.
fn left_out(begins: &str, start: NaiveDateTime, (here, zone): (Tz, Zone)) -> Option<String> {
    let told = value(begins);
    let head = &begins["DTSTART".len()..begins.len() - told.len()];
    let utc = here.from_local_datetime(&start).earliest()?;
    let at = match zone {
        _ if told.trim().len() == 8 => start.format("%Y%m%d").to_string(),
        _ if told.trim().ends_with('Z') => utc.with_timezone(&Utc).format(AT_UTC).to_string(),
        Zone::Floating => start.format(AT).to_string(),
        zone => utc.with_timezone(&zone).format(AT).to_string(),
    };
    Some(format!("EXDATE{head}{at}"))
}
