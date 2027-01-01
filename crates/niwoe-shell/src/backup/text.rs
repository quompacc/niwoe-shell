//! The words of the page "Datensicherung".

use niwoe_backup::Failure;
use niwoe_i18n::{date, decimal, t};
use std::path::Path;

/// Year, month, day, hour, minute.
type Time = (i32, u32, u32, u32, u32);

fn local(secs: i64) -> Time {
    // SAFETY: localtime_r writes into a zeroed tm we own.
    let mut tm = unsafe { std::mem::zeroed::<libc::tm>() };
    let time: libc::time_t = secs;
    unsafe { libc::localtime_r(&time, &mut tm) };
    (
        tm.tm_year + 1900,
        tm.tm_mon as u32 + 1,
        tm.tm_mday as u32,
        tm.tm_hour as u32,
        tm.tm_min as u32,
    )
}

/// "2026-12-23T14:13:35.7+01:00" as the clock stood then.
fn parse(time: &str) -> Option<Time> {
    let number = |range: std::ops::Range<usize>| time.get(range)?.parse::<u32>().ok();
    Some((
        number(0..4)? as i32,
        number(5..7)?,
        number(8..10)?,
        number(11..13)?,
        number(14..16)?,
    ))
}

fn say((y, m, d, h, min): Time, now: i64) -> String {
    let clock = niwoe_sys::local_time::clock(h, min);
    let day = |secs| {
        let (y, m, d, ..) = local(secs);
        (y, m, d)
    };
    if day(now) == (y, m, d) {
        t!("Today at {time}", time = clock)
    } else if day(now - 24 * 3600) == (y, m, d) {
        t!("Yesterday at {time}", time = clock)
    } else {
        format!("{}, {clock}", date(y, m, d))
    }
}

/// When something was: "Heute um 12:40", "21.12.2026, 13:05".
pub(crate) fn at(secs: i64) -> String {
    say(local(secs), super::now())
}

/// When a backup was made, from restic's time.
pub(crate) fn when(time: &str) -> String {
    parse(time).map_or_else(|| time.to_string(), |parts| say(parts, super::now()))
}

/// "2026-12-23 14.13": sorts by time, fits every file system.
pub(crate) fn folder_name(time: &str) -> String {
    parse(time).map_or_else(
        || "NIWOE".into(),
        |(y, m, d, h, min)| format!("{y:04}-{m:02}-{d:02} {h:02}.{min:02}"),
    )
}

pub(crate) fn size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["MB", "GB", "TB", "PB"];
    let mut value = bytes as f64 / 1e6;
    let mut unit = 0;
    while value >= 999.5 && unit + 1 < UNITS.len() {
        value /= 1000.0;
        unit += 1;
    }
    let digits = usize::from(value < 9.95 && unit > 0);
    format!("{} {}", decimal(value, digits), UNITS[unit])
}

pub(crate) fn days_without(days: i64) -> String {
    t!("No backup for {days} days", days = days)
}

/// Why there is no backup, and what helps. `place` names where it goes.
pub(crate) fn failure(failure: Failure, place: &str) -> String {
    match failure {
        Failure::Missing => t!(
            "“{place}” cannot be reached. It goes on by itself once it is there again.",
            place = place
        ),
        Failure::NoRestic => t!("The program restic is missing.").into(),
        Failure::WrongKey => t!("The key does not fit this backup.").into(),
        Failure::Busy => t!("Another program is using the backup right now.").into(),
        Failure::Full => t!("There is no space left on “{place}”.", place = place),
        Failure::ReadOnly => t!("“{place}” cannot be written to.", place = place),
        Failure::Cancelled => t!("Stopped. What was done by then is used next time.").into(),
        Failure::CutOff | Failure::Killed => {
            t!("It was cut off before it was done. It starts again by itself.").into()
        }
        Failure::Other => t!("Something went wrong. It is tried again later.").into(),
    }
}

pub(crate) fn damaged() -> &'static str {
    t!("Some of it can no longer be read. Set up a new backup in another place and keep this one until then.")
}

/// `path` with the home folder as "~".
pub(crate) fn short(path: &Path) -> String {
    let home = super::home();
    match home.as_ref().and_then(|home| path.strip_prefix(home).ok()) {
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

/// The sheet of paper with the key.
pub(super) fn key_page(key: &str) -> String {
    format!(
        "{}\n\n    {key}\n\n{}\n",
        t!("NIWOE: key of the backup"),
        t!("Whoever has this key and the drive can read all files. Keep it safe.")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_said_like_people_say_them() {
        let now = super::super::now();
        let (y, m, d, ..) = local(now);
        let today = format!("{y:04}-{m:02}-{d:02}T12:40:09.7+01:00");
        assert_eq!(when(&today), "Heute um 12:40");
        assert_eq!(when("2020-02-03T04:05:06Z"), "03.02.2020, 04:05");
        assert_eq!(when("?"), "?");
        assert_eq!(folder_name("2020-02-03T04:05:06Z"), "2020-02-03 04.05");
        assert!(at(now - 24 * 3600).starts_with("Gestern um "));
    }

    #[test]
    fn sizes_have_at_most_three_digits() {
        assert_eq!(size(0), "0 MB");
        assert_eq!(size(84_000_000_000), "84 GB");
        assert_eq!(size(1_234_000_000_000), "1,2 TB");
        assert_eq!(size(999_900_000), "1,0 GB");
    }
}
