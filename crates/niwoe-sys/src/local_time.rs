//! Local time: the zone, how the hours are written, and typed times.

use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

pub const ZONES: &str = "/usr/share/zoneinfo";
/// The system's zone: a link into [`ZONES`].
pub const LOCALTIME: &str = "/etc/localtime";
/// The service that sets the clock from the network, and the link that
/// turns it on (runit).
pub const NETWORK_SERVICE: &str = "/etc/sv/chronyd";
pub const NETWORK_LINK: &str = "/var/service/chronyd";

/// Whether systemd runs the system (Arch) and not runit (Void).
pub fn on_systemd() -> bool {
    Path::new("/run/systemd/system").exists()
}

/// Whether the network sets the clock; nothing without a service for it.
pub fn network_time() -> Option<bool> {
    if on_systemd() {
        let wanted = "/etc/systemd/system/sysinit.target.wants/systemd-timesyncd.service";
        return Path::new("/usr/lib/systemd/systemd-timesyncd")
            .exists()
            .then(|| std::fs::symlink_metadata(wanted).is_ok());
    }
    let on = Path::new(NETWORK_LINK).exists();
    (Path::new(NETWORK_SERVICE).join("run").exists() || on).then_some(on)
}

/// Times that can be set by hand: 2025 up to 2099.
pub const SETTABLE: std::ops::Range<i64> = 1_735_689_600..4_070_908_800;

static TWELVE: AtomicBool = AtomicBool::new(false);

/// Write times with twelve hours in this process from now on.
pub fn set_twelve_hours(on: bool) {
    TWELVE.store(on, Ordering::Relaxed);
}

/// "15:05", or "3:05 PM" with twelve hours.
pub fn clock(hour: u32, minute: u32) -> String {
    written(hour, minute, TWELVE.load(Ordering::Relaxed))
}

pub fn written(hour: u32, minute: u32, twelve: bool) -> String {
    if !twelve {
        return format!("{hour:02}:{minute:02}");
    }
    let half = if hour < 12 { "AM" } else { "PM" };
    let hour = match hour % 12 {
        0 => 12,
        hour => hour,
    };
    format!("{hour}:{minute:02} {half}")
}

/// Look at the system's zone again. glibc reads it once and `localtime_r`
/// never asks anew; `tzset` only checks the file when nothing changed.
pub fn refresh_zone() {
    extern "C" {
        fn tzset();
    }
    // SAFETY: tzset takes nothing and locks its own state; this process
    // never changes its environment while threads run.
    unsafe { tzset() }
}

/// Seconds since the epoch. Not `libc::time`: that reads the kernel's coarse
/// clock, which moves only with its tick. Right after a timer woke us at the
/// full minute it still names the second before, and a clock drawn then
/// would be a minute behind until the next one.
pub fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64)
}

/// Year, month, day, hour, minute.
pub type Time = (i32, u32, u32, u32, u32);

pub fn now() -> Option<Time> {
    at(unix_now())
}

/// Year, month and day of a time, where the user is.
pub fn date(seconds: i64) -> Option<(i32, u32, u32)> {
    at(seconds).map(|(year, month, day, _, _)| (year, month, day))
}

fn at(seconds: i64) -> Option<Time> {
    // SAFETY: valid pointers to locals; the result is checked.
    let tm = unsafe {
        let mut tm = std::mem::zeroed::<libc::tm>();
        if libc::localtime_r(&seconds, &mut tm).is_null() {
            return None;
        }
        tm
    };
    Some((
        tm.tm_year + 1900,
        tm.tm_mon as u32 + 1,
        tm.tm_mday as u32,
        tm.tm_hour as u32,
        tm.tm_min as u32,
    ))
}

/// Seconds since the epoch of a local time; `None` for one that does not
/// exist (31 February, the hour skipped in spring) or cannot be set.
pub fn seconds((year, month, day, hour, minute): Time) -> Option<i64> {
    let wanted = (
        year.checked_sub(1900)?,
        i32::try_from(month).ok()?.checked_sub(1)?,
        i32::try_from(day).ok()?,
        i32::try_from(hour).ok()?,
        i32::try_from(minute).ok()?,
    );
    // SAFETY: tm is plain data; mktime reads and corrects it in place.
    let (secs, tm) = unsafe {
        let mut tm = std::mem::zeroed::<libc::tm>();
        (tm.tm_year, tm.tm_mon, tm.tm_mday, tm.tm_hour, tm.tm_min) = wanted;
        // The zone knows whether it is summer.
        tm.tm_isdst = -1;
        (libc::mktime(&mut tm), tm)
    };
    let got = (tm.tm_year, tm.tm_mon, tm.tm_mday, tm.tm_hour, tm.tm_min);
    (got == wanted && SETTABLE.contains(&secs)).then_some(secs)
}

/// Whether `name` can be a zone: "Europe/Berlin", "UTC". Nothing that
/// leads out of the directory of zones.
pub fn is_zone_name(name: &str) -> bool {
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '+');
    let part =
        |part: &str| !part.is_empty() && !part.starts_with(['-', '+']) && part.chars().all(plain);
    name.len() <= 64 && name.split('/').count() <= 3 && name.split('/').all(part)
}

/// Whether `name` is a zone in `dir`: a file with the zone format's mark.
pub fn is_zone(dir: &Path, name: &str) -> bool {
    let mut mark = [0u8; 4];
    is_zone_name(name)
        && std::fs::File::open(dir.join(name)).is_ok_and(|mut file| {
            file.metadata().is_ok_and(|meta| meta.is_file())
                && file.read_exact(&mut mark).is_ok()
                && &mark == b"TZif"
        })
}

/// The zone a link such as [`LOCALTIME`] names.
pub fn zone_of(link: &Path) -> Option<String> {
    let target = std::fs::read_link(link).ok()?;
    let (_, name) = target.to_str()?.split_once("zoneinfo/")?;
    is_zone_name(name).then(|| name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The coarse clock fails this almost every time.
    #[test]
    fn the_new_second_is_there_as_soon_as_it_begins() {
        for _ in 0..3 {
            let next = unix_now() + 1;
            let at = std::time::UNIX_EPOCH + std::time::Duration::from_secs(next as u64);
            while let Ok(left) = at.duration_since(std::time::SystemTime::now()) {
                if left.is_zero() {
                    break;
                }
                std::thread::sleep(left);
            }
            assert!(unix_now() >= next);
        }
    }

    #[test]
    fn hours_are_written_both_ways() {
        for (hour, day, half) in [
            (0, "00:05", "12:05 AM"),
            (9, "09:05", "9:05 AM"),
            (12, "12:05", "12:05 PM"),
            (23, "23:05", "11:05 PM"),
        ] {
            assert_eq!(written(hour, 5, false), day);
            assert_eq!(written(hour, 5, true), half);
        }
    }

    #[test]
    fn only_zones_are_zones() {
        for good in [
            "Europe/Berlin",
            "UTC",
            "America/Argentina/Buenos_Aires",
            "Etc/GMT+5",
        ] {
            assert!(is_zone_name(good), "{good}");
        }
        for bad in [
            "",
            "/etc/passwd",
            "../x",
            "Europe/..",
            "Europe//Berlin",
            "-r",
            "a b",
            "a\n",
            "a/b/c/d",
        ] {
            assert!(!is_zone_name(bad), "{bad:?}");
        }
        let dir = std::env::temp_dir().join(format!("niwoe-zones-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Europe")).unwrap();
        std::fs::write(dir.join("Europe/Berlin"), b"TZif2...").unwrap();
        std::fs::write(dir.join("tzdata.zi"), b"# version").unwrap();
        std::fs::write(dir.join("README"), b"no zone").unwrap();
        assert!(is_zone(&dir, "Europe/Berlin"));
        for not in ["Europe", "README", "tzdata.zi", "Europe/Bonn"] {
            assert!(!is_zone(&dir, not), "{not}");
        }
        std::os::unix::fs::symlink("/usr/share/zoneinfo/Europe/Berlin", dir.join("link")).unwrap();
        assert_eq!(zone_of(&dir.join("link")).as_deref(), Some("Europe/Berlin"));
        assert_eq!(zone_of(&dir.join("README")), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_time_is_found_again_and_an_impossible_one_is_not() {
        let secs = seconds((2026, 12, 24, 11, 40)).unwrap();
        assert_eq!(secs % 60, 0);
        assert!(SETTABLE.contains(&secs));
        for bad in [
            (2026, 2, 31, 12, 0),
            (2026, 13, 1, 12, 0),
            (2026, 0, 1, 12, 0),
            (2026, 1, 1, 24, 0),
            (2026, 1, 1, 12, 60),
            (1999, 1, 1, 12, 0),
            (2150, 1, 1, 12, 0),
        ] {
            assert_eq!(seconds(bad), None, "{bad:?}");
        }
        assert!(now().is_some());
        refresh_zone();
    }
}
