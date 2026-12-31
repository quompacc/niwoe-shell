//! The clock of the lock screen and the login: the local time, and a timer
//! that wakes the main loop at the start of every minute (and when the
//! system clock is set), so an idle screen sleeps in between.

use niwoe_i18n::t;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};

/// The parts of the local time the lock screen and the login show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Now {
    pub hour: u8,
    pub minute: u8,
    /// 0 = Sunday.
    pub weekday: u8,
    pub day: u8,
    /// 0 = January.
    pub month: u8,
}

impl Now {
    pub fn local() -> Option<Now> {
        // SAFETY: time and localtime_r get valid pointers; the result is
        // checked for null before it is read.
        unsafe {
            let now = niwoe_sys::local_time::unix_now();
            let mut tm = std::mem::zeroed::<libc::tm>();
            if libc::localtime_r(&now, &mut tm).is_null() {
                return None;
            }
            Some(Now {
                hour: tm.tm_hour as u8,
                minute: tm.tm_min as u8,
                weekday: tm.tm_wday as u8,
                day: tm.tm_mday as u8,
                month: tm.tm_mon as u8,
            })
        }
    }

    /// "11:42", or "11:42 AM" when chosen.
    pub fn time(&self) -> String {
        niwoe_sys::local_time::clock(self.hour.into(), self.minute.into())
    }

    /// "Samstag, 19. Dezember".
    pub fn date(&self) -> String {
        day_words(self.weekday.into(), self.day.into(), self.month.into())
    }
}

/// "Samstag, 19. Dezember"; 0 is Sunday and January.
pub fn day_words(weekday: usize, day: u32, month: usize) -> String {
    let days: [&str; 7] = [
        t!("Sunday"),
        t!("Monday"),
        t!("Tuesday"),
        t!("Wednesday"),
        t!("Thursday"),
        t!("Friday"),
        t!("Saturday"),
    ];
    t!(
        "{weekday}, {day} {month}",
        weekday = days.get(weekday).copied().unwrap_or(""),
        day = day,
        month = month_word(month)
    )
}

/// 0 is January.
pub fn month_word(month: usize) -> &'static str {
    let months: [&str; 12] = [
        t!("January"),
        t!("February"),
        t!("March"),
        t!("April"),
        t!("May"),
        t!("June"),
        t!("July"),
        t!("August"),
        t!("September"),
        t!("October"),
        t!("November"),
        t!("December"),
    ];
    months.get(month).copied().unwrap_or("")
}

/// Fires at the start of every minute of the wall clock.
pub struct MinuteTimer {
    fd: OwnedFd,
}

impl MinuteTimer {
    pub fn new() -> std::io::Result<MinuteTimer> {
        // SAFETY: plain syscall; the fd is owned right after a success.
        let fd = unsafe {
            libc::timerfd_create(libc::CLOCK_REALTIME, libc::TFD_NONBLOCK | libc::TFD_CLOEXEC)
        };
        if fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        // SAFETY: `fd` is a fresh descriptor nobody else owns.
        let timer = MinuteTimer {
            fd: unsafe { OwnedFd::from_raw_fd(fd) },
        };
        timer.arm()?;
        Ok(timer)
    }

    /// Next minute boundary, then every 60 s. Setting the clock cancels
    /// the timer (`TFD_TIMER_CANCEL_ON_SET`), which wakes the loop too.
    fn arm(&self) -> std::io::Result<()> {
        // SAFETY: valid pointers to stack values.
        unsafe {
            let now = niwoe_sys::local_time::unix_now();
            let next = (now / 60 + 1) * 60;
            let spec = libc::itimerspec {
                it_interval: libc::timespec {
                    tv_sec: 60,
                    tv_nsec: 0,
                },
                it_value: libc::timespec {
                    tv_sec: next,
                    tv_nsec: 0,
                },
            };
            let flags = libc::TFD_TIMER_ABSTIME | libc::TFD_TIMER_CANCEL_ON_SET;
            if libc::timerfd_settime(self.fd.as_raw_fd(), flags, &spec, std::ptr::null_mut()) < 0 {
                return Err(std::io::Error::last_os_error());
            }
        }
        Ok(())
    }

    pub fn fd(&self) -> RawFd {
        self.fd.as_raw_fd()
    }

    /// Clear the expiry after a wake-up; re-arm if the clock was set.
    pub fn drain(&self) {
        let mut count = 0u64;
        // SAFETY: reads 8 bytes into a u64 on the stack.
        let read = unsafe {
            libc::read(
                self.fd.as_raw_fd(),
                (&mut count as *mut u64).cast(),
                std::mem::size_of::<u64>(),
            )
        };
        if read < 0 && std::io::Error::last_os_error().raw_os_error() == Some(libc::ECANCELED) {
            if let Err(error) = self.arm() {
                tracing::warn!("clock timer not re-armed: {error}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn german_date_and_padded_time() {
        let now = Now {
            hour: 9,
            minute: 5,
            weekday: 6,
            day: 19,
            month: 11,
        };
        assert_eq!(now.time(), "09:05");
        assert_eq!(now.date(), "Samstag, 19. Dezember");
    }

    #[test]
    fn the_timer_is_armed() {
        let timer = MinuteTimer::new().unwrap();
        assert!(timer.fd() >= 0);
        // Not yet due: draining does not block.
        timer.drain();
    }
}
