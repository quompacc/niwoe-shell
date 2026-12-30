//! Sizes, dates and counts the way the dialog writes them (German, like
//! the draft): "712 kB", "2,4 MB", "Heute, 09:12", "12.11.2026",
//! "8 Objekte".

use niwoe_i18n::t;
use niwoe_sys::local_time::clock;

/// A size in bytes, in decimal units with one decimal under ten.
pub fn size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["kB", "MB", "GB", "TB", "PB"];
    if bytes < 1000 {
        return if bytes == 1 {
            t!("1 byte").into()
        } else {
            t!("{count} bytes", count = bytes)
        };
    }
    let mut value = bytes as f64 / 1000.0;
    let mut unit = 0;
    while value >= 999.95 && unit + 1 < UNITS.len() {
        value /= 1000.0;
        unit += 1;
    }
    if value < 9.95 {
        format!("{} {}", niwoe_i18n::decimal(value, 1), UNITS[unit])
    } else {
        format!("{:.0} {}", value, UNITS[unit])
    }
}

/// How many things a folder holds.
pub fn count(n: u32) -> String {
    match n {
        0 => t!("empty").into(),
        1 => t!("1 item").into(),
        n => t!("{count} items", count = n),
    }
}

/// Who may read, write and run it: its owner, the group, all others.
pub fn rights(mode: u32) -> String {
    let signs = "rwxrwxrwx".chars().enumerate();
    signs
        .map(|(i, sign)| if mode & (0o400 >> i) != 0 { sign } else { '-' })
        .collect()
}

/// A local calendar day and time of day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Local {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    /// Days since the epoch in local time (for "Heute"/"Gestern").
    pub days: i64,
}

/// `secs` since the epoch in the local time zone (`localtime_r`).
pub fn now() -> Option<Local> {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    local(since.map_or(0, |d| d.as_secs() as i64))
}

pub fn local(secs: i64) -> Option<Local> {
    let t: libc::time_t = secs;
    // SAFETY: `tm` is plain data; localtime_r only writes into it and
    // reads the time zone, which glibc keeps thread-safe for _r.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: both pointers are valid for the call.
    let ok = unsafe { !libc::localtime_r(&t, &mut tm).is_null() };
    if !ok {
        return None;
    }
    let offset = tm.tm_gmtoff;
    Some(Local {
        year: tm.tm_year + 1900,
        month: (tm.tm_mon + 1) as u32,
        day: tm.tm_mday as u32,
        hour: tm.tm_hour as u32,
        minute: tm.tm_min as u32,
        days: (secs + offset).div_euclid(86_400),
    })
}

/// The date of a change, seen from `now`: "Heute, 09:12",
/// "Gestern, 18:40", else "12.11.2026".
pub fn date(when: Option<Local>, now: Option<Local>) -> String {
    let Some(when) = when else {
        return String::new();
    };
    let days_ago = now.map(|now| now.days - when.days);
    match days_ago {
        Some(0) => format!("{}, {}", t!("Today"), clock(when.hour, when.minute)),
        Some(1) => format!("{}, {}", t!("Yesterday"), clock(when.hour, when.minute)),
        _ => niwoe_i18n::date(when.year, when.month, when.day),
    }
}

/// The same with the time of day on every day: "12.11.2026, 09:12".
pub fn moment(when: Option<Local>, now: Option<Local>) -> String {
    let day = date(when, now);
    match (when, now) {
        (Some(when), Some(now)) if now.days - when.days > 1 || when.days > now.days => {
            format!("{day}, {}", clock(when.hour, when.minute))
        }
        _ => day,
    }
}

/// Where there is little room: "09:12" today, "Gestern", "12.11.2026".
pub fn short(when: Option<Local>, now: Option<Local>) -> String {
    match (when, now) {
        (Some(when), Some(now)) if when.days == now.days => clock(when.hour, when.minute),
        (Some(when), Some(now)) if when.days + 1 == now.days => t!("Yesterday").into(),
        _ => date(when, now),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_like_the_draft() {
        assert_eq!(size(0), "0 Bytes");
        assert_eq!(size(1), "1 Byte");
        assert_eq!(size(999), "999 Bytes");
        assert_eq!(size(712_000), "712 kB");
        assert_eq!(size(2_400_000), "2,4 MB");
        assert_eq!(size(1_100_000), "1,1 MB");
        assert_eq!(size(86_000_000), "86 MB");
        assert_eq!(size(16_000_000_000), "16 GB");
        assert_eq!(size(999_990), "1,0 MB");
    }

    #[test]
    fn counts() {
        assert_eq!(count(0), "leer");
        assert_eq!(count(1), "1 Objekt");
        assert_eq!(count(14), "14 Objekte");
    }

    #[test]
    fn rights_read_as_everywhere() {
        assert_eq!(rights(0o100_644), "rw-r--r--");
        assert_eq!(rights(0o40_750), "rwxr-x---");
        assert_eq!(rights(0), "---------");
    }

    #[test]
    fn dates_say_today_and_yesterday() {
        let at = |days, hour, minute| Local {
            year: 2026,
            month: 12,
            day: 21,
            hour,
            minute,
            days,
        };
        let now = Some(at(100, 10, 0));
        assert_eq!(date(Some(at(100, 9, 12)), now), "Heute, 09:12");
        assert_eq!(date(Some(at(99, 18, 40)), now), "Gestern, 18:40");
        assert_eq!(date(Some(at(90, 0, 0)), now), "21.12.2026");
        assert_eq!(date(None, now), "");
    }

    #[test]
    fn local_time_is_a_real_day() {
        let l = local(1_800_000_000).expect("local time");
        assert!((1..=12).contains(&l.month) && (1..=31).contains(&l.day));
        assert!(l.year >= 2027);
    }
}
