//! The words of the page an appointment is written down on, and how a day
//! and a time that were typed are read.

use chrono::{Datelike, NaiveDate, NaiveDateTime, NaiveTime, Timelike};
use niwoe_i18n::t;
use niwoe_mail::cal::change::Every;
use niwoe_mail::cal::write::NotDone;
use niwoe_mail::net::Trouble;
use niwoe_sys::local_time;

use super::plan::Bit;

pub fn date_word(at: NaiveDateTime) -> String {
    niwoe_i18n::date(at.year(), at.month(), at.day())
}

pub fn hour_word(at: NaiveDateTime) -> String {
    local_time::clock(at.hour(), at.minute())
}

/// "14.1.", "14.01.27", "2027-01-14" or "14"; what is not said is as in
/// `like`.
pub fn read_day(text: &str, like: NaiveDate) -> Option<NaiveDate> {
    let text = text.trim();
    let number = |s: &str| s.trim().parse::<u32>().ok().filter(|_| s.trim().len() <= 4);
    let year = |s: &str| {
        let n = number(s)? as i32;
        match s.trim().len() {
            2 => Some(2000 + n),
            4 => Some(n),
            _ => None,
        }
    };
    if text.contains('-') {
        let parts: Vec<&str> = text.split('-').collect();
        let [y, m, d] = parts[..] else { return None };
        return NaiveDate::from_ymd_opt(year(y)?, number(m)?, number(d)?);
    }
    let parts = text.strip_suffix('.').unwrap_or(text).split('.');
    match parts.collect::<Vec<_>>()[..] {
        [d] => like.with_day(number(d)?),
        [d, m] => NaiveDate::from_ymd_opt(like.year(), number(m)?, number(d)?),
        [d, m, y] => NaiveDate::from_ymd_opt(year(y)?, number(m)?, number(d)?),
        _ => None,
    }
}

/// "9", "930", "9:30", "9.30" or "9:30 pm".
pub fn read_hour(text: &str) -> Option<NaiveTime> {
    let text = text.trim().to_lowercase();
    let (text, half) = match (text.strip_suffix("am"), text.strip_suffix("pm")) {
        (Some(rest), _) => (rest.trim_end(), Some(0)),
        (_, Some(rest)) => (rest.trim_end(), Some(12)),
        _ => (&*text, None),
    };
    let (hour, minute) = match text.split_once([':', '.']) {
        Some(both) => both,
        None if text.is_ascii() && text.len() > 2 => text.split_at(text.len() - 2),
        None => (text, "0"),
    };
    let number = |s: &str| s.parse::<u32>().ok().filter(|_| s.len() <= 2);
    let hour = match (number(hour)?, half) {
        (1..=12, Some(half)) => number(hour)? % 12 + half,
        (_, Some(_)) => return None,
        (hour, None) => hour,
    };
    NaiveTime::from_hms_opt(hour, number(minute)?, 0)
}

/// The name of a part, beside it, in it or over it.
pub fn word(bit: Bit) -> &'static str {
    match bit {
        Bit::Title => t!("Title##event"),
        Bit::WholeDay => t!("All day"),
        Bit::FromDay => t!("Begins"),
        Bit::ToDay => t!("Ends"),
        Bit::Every => t!("Repeat"),
        Bit::Calendar => t!("Calendar"),
        Bit::Place => t!("Place##event"),
        Bit::Notes => t!("Notes"),
        Bit::Cancel => t!("Cancel"),
        Bit::Save => t!("Save"),
        Bit::FromHour | Bit::ToHour => "",
    }
}

pub fn every_word(every: Option<Every>) -> &'static str {
    match every {
        None => t!("Never##repeat"),
        Some(Every::Day) => t!("Every day"),
        Some(Every::Week) => t!("Every week"),
        Some(Every::Month) => t!("Every month"),
        Some(Every::Year) => t!("Every year"),
    }
}

/// Why an appointment is not at the provider as the user wants it.
pub fn not_done(why: NotDone) -> String {
    let word = match why {
        NotDone::Elsewhere => t!("Not done: the appointment was changed or deleted somewhere else meanwhile. The calendar shows it as it is now."),
        NotDone::Refused => t!("Not done: the provider does not take this change."),
        NotDone::Net(Trouble::Rejected | Trouble::AppPassword | Trouble::Off) => {
            t!("Not done: the calendar server does not accept the password.")
        }
        NotDone::Net(Trouble::Unsafe) => {
            t!("Not done: no safe connection to the calendar server.")
        }
        NotDone::Net(_) => t!("Not done: the calendar server cannot be reached. Please try again."),
    };
    word.into()
}
