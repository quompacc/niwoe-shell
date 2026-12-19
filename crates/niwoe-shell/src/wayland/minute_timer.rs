//! A wake-up at the start of every minute of the wall clock.
//!
//! A monotonic timer stands still while the machine sleeps, so after a
//! resume the clock would lag by up to a minute. This `timerfd` runs on
//! `CLOCK_REALTIME` with absolute expiries: it fires as soon as the wall
//! clock has passed the minute, including right after a resume, and
//! setting the clock (`TFD_TIMER_CANCEL_ON_SET`) wakes it as well. Same
//! design as the lock screen's clock (`niwoe-lock/src/clock.rs`).

use std::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, OwnedFd};

pub(crate) struct MinuteTimer {
    fd: OwnedFd,
}

/// The first full minute after `now` (seconds since the epoch). Time zone
/// offsets are whole minutes, so this is a local minute boundary too.
fn next_boundary(now: i64) -> i64 {
    (now.div_euclid(60) + 1) * 60
}

impl MinuteTimer {
    pub(crate) fn new() -> std::io::Result<MinuteTimer> {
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

    /// Next minute boundary, then every 60 s.
    fn arm(&self) -> std::io::Result<()> {
        // SAFETY: `time` accepts a null pointer.
        let now = unsafe { libc::time(std::ptr::null_mut()) };
        let spec = libc::itimerspec {
            it_interval: libc::timespec {
                tv_sec: 60,
                tv_nsec: 0,
            },
            it_value: libc::timespec {
                tv_sec: next_boundary(now),
                tv_nsec: 0,
            },
        };
        let flags = libc::TFD_TIMER_ABSTIME | libc::TFD_TIMER_CANCEL_ON_SET;
        // SAFETY: valid fd and a pointer to a stack value.
        if unsafe { libc::timerfd_settime(self.fd.as_raw_fd(), flags, &spec, std::ptr::null_mut()) }
            < 0
        {
            return Err(std::io::Error::last_os_error());
        }
        Ok(())
    }

    /// Clear the expiry after a wake-up. A read that fails with `ECANCELED`
    /// means the clock was set: arm again from the new time.
    pub(crate) fn drain(&self) {
        let mut count = 0u64;
        // SAFETY: reads at most 8 bytes into a u64 on the stack.
        let read = unsafe {
            libc::read(
                self.fd.as_raw_fd(),
                (&mut count as *mut u64).cast(),
                std::mem::size_of::<u64>(),
            )
        };
        if read < 0 && std::io::Error::last_os_error().raw_os_error() == Some(libc::ECANCELED) {
            tracing::info!("wall clock was set; minute timer re-armed");
            if let Err(error) = self.arm() {
                tracing::warn!("minute timer not re-armed: {error}");
            }
        }
    }
}

impl AsFd for MinuteTimer {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.fd.as_fd()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_boundary_is_the_next_full_minute() {
        assert_eq!(next_boundary(0), 60);
        assert_eq!(next_boundary(59), 60);
        assert_eq!(next_boundary(60), 120);
        assert_eq!(next_boundary(1_766_150_401), 1_766_150_460);
    }

    #[test]
    fn the_timer_is_armed_and_draining_does_not_block() {
        let timer = MinuteTimer::new().unwrap();
        let mut spec = unsafe { std::mem::zeroed::<libc::itimerspec>() };
        // SAFETY: valid fd and pointer.
        assert_eq!(
            unsafe { libc::timerfd_gettime(timer.fd.as_raw_fd(), &mut spec) },
            0
        );
        // Relative time left until the first expiry: within a minute.
        let left = spec.it_value.tv_sec as f64 + spec.it_value.tv_nsec as f64 / 1e9;
        assert!(left > 0.0 && left <= 60.0, "{left}");
        assert_eq!(spec.it_interval.tv_sec, 60);
        timer.drain();
    }
}
