//! When something takes place: the text of an appointment becomes days and
//! times where the user is. `calcard` reads it and works out the series;
//! what it gets wrong with times in UTC is put right before ([`mend`]).

use calcard::common::timezone::Tz;
use calcard::common::PartialDateTime;
use calcard::icalendar::dates::TimeOrDelta;
use calcard::icalendar::{
    ICalendar, ICalendarComponent, ICalendarEntry, ICalendarParameter, ICalendarParameterName,
    ICalendarParameterValue, ICalendarProperty, ICalendarStatus, ICalendarValue,
};
use chrono::{DateTime, Datelike, Days, NaiveDate, NaiveDateTime, TimeDelta, TimeZone, Timelike};
use niwoe_sys::local_time;

use crate::clean::{clean_lines, clean_text};

/// More times of one series are not worked out: one can be made up that
/// takes place every second.
const MOST_TIMES: usize = 50_000;
pub(super) const MOST_TITLE: usize = 300;
pub(super) const MOST_NOTES: usize = 4_000;

/// One time something takes place, in local time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Happening {
    /// Its number in the database; all times of a series have the same.
    pub event: i64,
    pub calendar: i64,
    pub title: String,
    pub place: String,
    pub notes: String,
    pub start: NaiveDateTime,
    /// The first moment it is over.
    pub end: NaiveDateTime,
    pub whole_day: bool,
    pub repeats: bool,
    pub cancelled: bool,
    /// Others are invited: they would hear of a change.
    pub guests: bool,
}

impl Happening {
    /// Whether some of it is on `day`.
    pub fn is_on(&self, day: NaiveDate) -> bool {
        let last = match self.end > self.start {
            true => self.end - TimeDelta::seconds(1),
            false => self.start,
        };
        (self.start.date()..=last.date()).contains(&day)
    }
}

/// The zone the user is in.
pub fn zone() -> chrono_tz::Tz {
    let name = local_time::zone_of(std::path::Path::new(local_time::LOCALTIME));
    let zone = name.and_then(|name| name.parse().ok());
    zone.unwrap_or(chrono_tz::UTC)
}

pub fn here() -> Tz {
    Tz::Tz(zone())
}

/// The first and the last day something may take place on, for the database.
/// Without a last one it has no end. Generous by a day: zones differ.
pub fn span(raw: &str) -> Option<(NaiveDate, Option<NaiveDate>)> {
    let calendar = ICalendar::parse(raw).ok()?;
    let endless = calendar
        .components
        .iter()
        .filter(|c| c.component_type.is_event())
        .any(|c| rules(c).any(|r| r.count.is_none() && r.until.is_none()));
    let all = times(calendar, Tz::UTC, None);
    let first = all.iter().map(|t| t.start.date()).min()?;
    let last = all.iter().map(|t| t.end.date()).max()?;
    let first = first.checked_sub_days(Days::new(1))?;
    let last = last.checked_add_days(Days::new(1));
    let cut = all.len() >= MOST_TIMES;
    Some((first, last.filter(|_| !endless && !cut)))
}

/// Every time it takes place on one of the days from `from` up to `to`.
pub fn happenings(
    (event, calendar): (i64, i64),
    raw: &str,
    zone: Tz,
    (from, to): (NaiveDate, NaiveDate),
) -> Vec<Happening> {
    let Ok(read) = ICalendar::parse(raw) else {
        return Vec::new();
    };
    let words: Vec<_> = read.components.iter().map(Words::of).collect();
    // A time zone repeats, too: every year the clocks change.
    let series = |c: &ICalendarComponent| c.component_type.is_event() && c.is_recurrent();
    let repeats = read.components.iter().any(series);
    let invited = |c: &ICalendarComponent| c.has_property(&ICalendarProperty::Attendee);
    let guests = read.components.iter().any(invited);
    let mut out: Vec<Happening> = times(read, zone, Some(to))
        .into_iter()
        .filter(|t| t.start.date() <= to && t.end.date() >= from)
        .filter_map(|t| {
            let words = words.get(t.component)?;
            Some(Happening {
                event,
                calendar,
                title: words.title.clone(),
                place: words.place.clone(),
                notes: words.notes.clone(),
                start: t.start,
                end: t.end,
                whole_day: words.whole_day,
                repeats,
                cancelled: words.cancelled,
                guests,
            })
        })
        .collect();
    // It may have ended at midnight, before the first day.
    out.retain(|h| h.start.date() >= from || h.is_on(from));
    out
}

/// Which appointment of the text is the one that begins at `start`, counted
/// from its top, and the zone its own start is told in.
pub(super) fn part_at(raw: &str, start: NaiveDateTime, here: Tz) -> Option<(usize, Tz)> {
    let read = ICalendar::parse(raw).ok()?;
    let zones = zones(&read, here);
    let events: Vec<bool> = read
        .components
        .iter()
        .map(|c| c.component_type.is_event())
        .collect();
    let all = times(read, here, Some(start.date()));
    let found = all.iter().find(|t| t.start == start)?.component;
    let before = events[..found].iter().filter(|is| **is).count();
    Some((before, zones[found]?))
}

/// When the only one in the text begins and ends, and whether it lasts whole
/// days.
pub(super) fn only_time(raw: &str, here: Tz) -> Option<(NaiveDateTime, NaiveDateTime, bool)> {
    let read = ICalendar::parse(raw).ok()?;
    let whole: Vec<bool> = read
        .components
        .iter()
        .map(|c| Words::of(c).whole_day)
        .collect();
    match &times(read, here, None)[..] {
        [one] => Some((one.start, one.end, *whole.get(one.component)?)),
        _ => None,
    }
}

/// Day by day; what lasts whole days comes before the hours.
pub fn in_order(all: &mut [Happening]) {
    all.sort_by(|a, b| {
        let key = |h: &Happening| (h.start.date(), !h.whole_day, h.start);
        key(a).cmp(&key(b)).then_with(|| a.title.cmp(&b.title))
    });
}

struct Words {
    title: String,
    place: String,
    notes: String,
    whole_day: bool,
    cancelled: bool,
}

impl Words {
    fn of(from: &ICalendarComponent) -> Words {
        let text = |what| {
            let entry = from.property(&what);
            entry
                .and_then(|e| e.values.first()?.as_text())
                .unwrap_or("")
        };
        let start = from.property(&ICalendarProperty::Dtstart);
        Words {
            title: clean_text(text(ICalendarProperty::Summary), MOST_TITLE),
            place: clean_text(text(ICalendarProperty::Location), MOST_TITLE),
            notes: clean_lines(text(ICalendarProperty::Description), MOST_NOTES)
                .trim()
                .to_owned(),
            whole_day: start.and_then(moment).is_some_and(|at| at.hour.is_none()),
            cancelled: from.status() == Some(&ICalendarStatus::Cancelled),
        }
    }
}

struct Time {
    component: usize,
    start: NaiveDateTime,
    end: NaiveDateTime,
}

fn times(mut calendar: ICalendar, zone: Tz, until: Option<NaiveDate>) -> Vec<Time> {
    // To-dos and the like have times, too.
    for other in &mut calendar.components {
        if !other.component_type.is_event() && other.component_type.has_time_ranges() {
            other.entries.clear();
        }
    }
    mend(&mut calendar, zone, until);
    let open: Vec<bool> = calendar.components.iter().map(has_no_end).collect();
    let local = |at: DateTime<Tz>| match at.timezone() {
        Tz::Floating => at.naive_local(),
        _ => at.with_timezone(&zone).naive_local(),
    };
    let all = calendar.expand_dates(zone, MOST_TIMES).events.into_iter();
    all.map(|event| {
        let start = local(event.start);
        let end = match event.end {
            _ if open.get(event.comp_id as usize) == Some(&true) => start,
            TimeOrDelta::Time(end) => local(end),
            TimeOrDelta::Delta(long) => start.checked_add_signed(long).unwrap_or(start),
        };
        Time {
            component: event.comp_id as usize,
            start,
            end: end.max(start),
        }
    })
    .collect()
}

/// A time of day without an end is a moment, not the rest of the day.
fn has_no_end(component: &ICalendarComponent) -> bool {
    let start = component.property(&ICalendarProperty::Dtstart);
    start.and_then(moment).is_some_and(|at| at.hour.is_some())
        && !component.has_property(&ICalendarProperty::Dtend)
        && !component.has_property(&ICalendarProperty::Duration)
}

fn moment(entry: &ICalendarEntry) -> Option<&PartialDateTime> {
    entry.values.first()?.as_partial_date_time()
}

fn rules(
    component: &ICalendarComponent,
) -> impl Iterator<Item = &calcard::icalendar::ICalendarRecurrenceRule> {
    let values = component.entries.iter().flat_map(|e| &e.values);
    values.filter_map(|value| match value {
        ICalendarValue::RecurrenceRule(rule) => Some(&**rule),
        _ => None,
    })
}

/// The zone each part says its start in.
fn zones(calendar: &ICalendar, here: Tz) -> Vec<Option<Tz>> {
    let known = calendar.build_tz_resolver().with_default(here);
    let of = |component: &ICalendarComponent| {
        let start = component.property(&ICalendarProperty::Dtstart)?;
        Some(match moment(start)?.tz_hour {
            Some(_) if start.tz_id().is_none() => Tz::UTC,
            _ => known.resolve_or_default(start.tz_id()),
        })
    };
    calendar.components.iter().map(of).collect()
}

/// calcard (0.3.14) counts a series in local time even when it is told in
/// UTC, and compares its end in UTC with local time: it is an hour or two
/// off, or misses its last day. So the start names its zone, and the end is
/// told in that one. A series without an end ends after `until`. A time the
/// clocks show twice or never would be dropped: it is told in UTC. And one
/// of a series that was moved counts only with the version of the series,
/// though each has its own: without versions both are the same.
fn mend(calendar: &mut ICalendar, here: Tz, until: Option<NaiveDate>) {
    let zones = zones(calendar, here);
    let last = until.and_then(|day| day.checked_add_days(Days::new(2)));
    let last = last.and_then(|day| day.and_hms_opt(0, 0, 0));
    for (component, zone) in calendar.components.iter_mut().zip(zones) {
        let Some(zone) = zone else { continue };
        let series = component.is_recurrent();
        let version = |e: &ICalendarEntry| e.name == ICalendarProperty::Sequence;
        component.entries.retain(|e| !version(e));
        for entry in &mut component.entries {
            let start = entry.name == ICalendarProperty::Dtstart;
            if start && series && zone == Tz::UTC && entry.tz_id().is_none() {
                entry.params.push(ICalendarParameter {
                    name: ICalendarParameterName::Tzid,
                    value: ICalendarParameterValue::Text("UTC".into()),
                });
            }
            let ends = start || entry.name == ICalendarProperty::Dtend;
            for value in &mut entry.values {
                match value {
                    ICalendarValue::RecurrenceRule(rule) => {
                        if let Some(end) = rule.until.as_mut().filter(|u| u.tz_hour.is_some()) {
                            if let Some(at) = end.to_date_time_with_tz(zone) {
                                *end = told(at.with_timezone(&zone).naive_local(), false);
                            }
                        }
                        if rule.until.is_none() && rule.count.is_none() {
                            rule.until = last.map(|at| told(at, false));
                        }
                    }
                    ICalendarValue::PartialDateTime(at) if ends && !series => {
                        if let Some(utc) = odd(at, zone) {
                            **at = told(utc, true);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

/// The time in UTC of one the clocks of `zone` show twice or never.
fn odd(at: &PartialDateTime, zone: Tz) -> Option<NaiveDateTime> {
    if at.tz_hour.is_some() || at.hour.is_none() || zone == Tz::Floating {
        return None;
    }
    let local = at.to_date_time()?.date_time;
    let found = zone.from_local_datetime(&local);
    if found.single().is_some() {
        return None;
    }
    let later = || zone.from_local_datetime(&(local + TimeDelta::hours(1)));
    let real = found.earliest().or_else(|| later().earliest())?;
    Some(real.naive_utc())
}

fn told(at: NaiveDateTime, utc: bool) -> PartialDateTime {
    PartialDateTime {
        year: u16::try_from(at.year()).ok(),
        month: Some(at.month() as u8),
        day: Some(at.day() as u8),
        hour: Some(at.hour() as u8),
        minute: Some(at.minute() as u8),
        second: Some(at.second() as u8),
        tz_hour: utc.then_some(0),
        tz_minute: utc.then_some(0),
        tz_minus: false,
    }
}
