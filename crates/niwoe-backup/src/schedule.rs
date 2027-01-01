//! When a backup is due. Days are those of the wall clock, so "daily" means
//! once a day whenever the machine is on, not every 24 hours.

use crate::{Every, Record, Settings};

const HOUR: i64 = 3600;
const DAY: i64 = 24 * HOUR;
/// After a failure: not again before this, unless a drive comes.
const AGAIN: i64 = 15 * 60;
/// After the user stopped one: they had a reason.
const AFTER_STOP: i64 = 3 * HOUR;

/// Local days since 1970 of a time.
pub fn day(secs: i64) -> i64 {
    // SAFETY: localtime_r writes into a zeroed tm we own.
    let mut tm = unsafe { std::mem::zeroed::<libc::tm>() };
    let time: libc::time_t = secs;
    unsafe { libc::localtime_r(&time, &mut tm) };
    (secs + tm.tm_gmtoff).div_euclid(DAY)
}

pub fn due(settings: &Settings, record: &Record, now: i64) -> bool {
    if !settings.on || settings.every == Every::Never {
        return false;
    }
    // A clock that was set back must not stop the backups.
    let last = if record.last_success > now {
        0
    } else {
        record.last_success
    };
    let wait = match record.failure.as_str() {
        "" | "cut-off" => 0,
        "cancelled" => AFTER_STOP,
        _ => AGAIN,
    };
    if (0..wait).contains(&(now - record.last_try)) {
        return false;
    }
    match settings.every {
        Every::Hour => now - last >= HOUR,
        Every::Day => day(last) < day(now),
        Every::Week => day(now) - day(last) >= 7,
        Every::Never => false,
    }
}

/// Whether it is time to read the backup again: every month, and a damaged
/// one every week, as the trouble may have been the cable.
pub fn test_due(record: &Record, now: i64) -> bool {
    let wait = if record.damaged { 7 } else { 30 };
    let last = record.last_test.max(record.since);
    last > now || day(now) - day(last) >= wait
}

/// Whole days without a backup when that is worth a word: three, or ten
/// for a weekly one.
pub fn overdue(settings: &Settings, record: &Record, now: i64) -> Option<i64> {
    let limit = match settings.every {
        _ if !settings.on => return None,
        Every::Hour | Every::Day => 3,
        Every::Week => 10,
        Every::Never => return None,
    };
    let days = day(now) - day(record.last_success.max(record.since));
    (days >= limit).then_some(days)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Noon of a day, whatever the time zone.
    const NOON: i64 = 20_000 * DAY + DAY / 2;

    fn settings(every: Every) -> Settings {
        Settings {
            every,
            ..Settings::new("/x".into())
        }
    }

    fn after(last_success: i64) -> Record {
        Record {
            last_success,
            ..Record::default()
        }
    }

    #[test]
    fn a_day_is_a_day_of_the_clock() {
        let daily = settings(Every::Day);
        assert!(due(&daily, &Record::default(), NOON));
        assert!(!due(&daily, &after(NOON - 60), NOON));
        assert!(due(&daily, &after(NOON - DAY + HOUR), NOON));
        assert!(due(&daily, &after(NOON + 5 * DAY), NOON), "clock set back");
    }

    #[test]
    fn the_backup_is_read_once_a_month() {
        let mut record = after(NOON);
        record.since = NOON - 29 * DAY;
        assert!(!test_due(&record, NOON));
        assert!(test_due(&record, NOON + DAY));
        record.last_test = NOON;
        assert!(!test_due(&record, NOON + 7 * DAY));
        record.damaged = true;
        assert!(test_due(&record, NOON + 7 * DAY));
    }

    #[test]
    fn hours_weeks_and_by_hand() {
        assert!(!due(&settings(Every::Hour), &after(NOON - HOUR + 1), NOON));
        assert!(due(&settings(Every::Hour), &after(NOON - HOUR), NOON));
        assert!(!due(&settings(Every::Week), &after(NOON - 6 * DAY), NOON));
        assert!(due(&settings(Every::Week), &after(NOON - 7 * DAY), NOON));
        assert!(!due(&settings(Every::Never), &Record::default(), NOON));
        let off = Settings {
            on: false,
            ..settings(Every::Day)
        };
        assert!(!due(&off, &Record::default(), NOON));
    }

    #[test]
    fn only_the_end_of_the_session_needs_no_pause() {
        let daily = settings(Every::Day);
        let after = |failure: &str| Record {
            failure: failure.into(),
            last_try: NOON - 60,
            ..Record::default()
        };
        assert!(due(&daily, &after("cut-off"), NOON));
        // Short of memory it would be killed again, every minute
        assert!(!due(&daily, &after("killed"), NOON));
        assert!(due(&daily, &after("killed"), NOON + AGAIN));
    }

    #[test]
    fn a_failure_waits_before_the_next_try() {
        let daily = settings(Every::Day);
        let mut record = Record {
            failure: "missing".into(),
            last_try: NOON - 60,
            ..Record::default()
        };
        assert!(!due(&daily, &record, NOON));
        record.last_try = NOON - AGAIN;
        assert!(due(&daily, &record, NOON));
        record.failure = "cancelled".into();
        assert!(!due(&daily, &record, NOON));
        record.last_try = NOON - AFTER_STOP;
        assert!(due(&daily, &record, NOON));
    }

    #[test]
    fn missing_backups_are_worth_a_word_after_three_days() {
        let daily = settings(Every::Day);
        assert_eq!(overdue(&daily, &after(NOON - 2 * DAY), NOON), None);
        assert_eq!(overdue(&daily, &after(NOON - 3 * DAY), NOON), Some(3));
        let new = Record {
            since: NOON - DAY,
            ..Record::default()
        };
        assert_eq!(overdue(&daily, &new, NOON), None);
        assert_eq!(
            overdue(&settings(Every::Week), &after(NOON - 9 * DAY), NOON),
            None
        );
    }
}
