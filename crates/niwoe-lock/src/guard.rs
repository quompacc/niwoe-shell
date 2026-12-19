//! When the lock's guard starts the lock again (`niwoe-guard` runs it).
//!
//! If the lock dies after it had locked the session (a crash, a kill), niri
//! keeps the session locked but nothing could unlock it any more. So every
//! end but an unlock (or a lost compositor) starts a new lock, which takes
//! the session over, as
//! long as any lock of this guard had locked it. A first lock the
//! compositor refused (another one is active) is not retried. A refused
//! new lock after a crash is retried a few times, after the guard's short,
//! growing pause: niri may still hold the dead lock until it notices that
//! its client is gone.

use niwoe_guard::{Ended, Next};

/// Exit code of a lock the compositor refused.
pub(crate) const REFUSED: u8 = 2;

/// Exit code of a lock that found no (usable) compositor: final, a restart
/// cannot help, and without a compositor there is no session to keep locked.
pub(crate) const NO_COMPOSITOR: u8 = 3;

/// Refused new locks in a row after a crash before the guard gives up;
/// with the guard's pauses (0.2, 0.4, 0.8, 1.6 s) about three seconds.
const MAX_REFUSED_RELOCKS: u32 = 5;

pub(crate) fn decide(ended: &Ended) -> Next {
    match ended.code {
        Some(0) => Next::Exit(0),
        Some(code) if code == i32::from(NO_COMPOSITOR) => Next::Exit(NO_COMPOSITOR),
        Some(code) if code == i32::from(REFUSED) => {
            if ended.ever_reported && ended.quick_failures < MAX_REFUSED_RELOCKS {
                Next::Restart
            } else {
                Next::Exit(REFUSED)
            }
        }
        _ if ended.ever_reported => Next::Restart,
        _ => Next::Exit(ended.exit_code()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ended(code: Option<i32>, signal: Option<i32>, ever_reported: bool) -> Ended {
        Ended {
            code,
            signal,
            ever_reported,
            ..Ended::default()
        }
    }

    #[test]
    fn unlock_ends_the_guard() {
        assert_eq!(decide(&ended(Some(0), None, true)), Next::Exit(0));
    }

    #[test]
    fn any_end_after_locking_restarts_the_lock() {
        assert_eq!(
            decide(&ended(None, Some(libc::SIGKILL), true)),
            Next::Restart
        );
        // Even a polite stop: the session is still locked.
        assert_eq!(
            decide(&ended(None, Some(libc::SIGTERM), true)),
            Next::Restart
        );
        assert_eq!(decide(&ended(Some(1), None, true)), Next::Restart);
        assert_eq!(decide(&ended(Some(101), None, true)), Next::Restart);
    }

    #[test]
    fn a_failure_before_any_lock_is_passed_on() {
        assert_eq!(decide(&ended(Some(1), None, false)), Next::Exit(1));
        assert_eq!(
            decide(&ended(None, Some(libc::SIGSEGV), false)),
            Next::Exit(1)
        );
    }

    #[test]
    fn no_compositor_ends_the_guard_even_after_a_lock() {
        let gone = ended(Some(i32::from(NO_COMPOSITOR)), None, true);
        assert_eq!(decide(&gone), Next::Exit(NO_COMPOSITOR));
    }

    #[test]
    fn a_refused_first_lock_is_not_retried() {
        assert_eq!(decide(&ended(Some(2), None, false)), Next::Exit(REFUSED));
    }

    #[test]
    fn a_refused_relock_after_a_crash_is_retried_a_few_times() {
        let mut relock = ended(Some(2), None, true);
        for quick_failures in 1..MAX_REFUSED_RELOCKS {
            relock.quick_failures = quick_failures;
            assert_eq!(decide(&relock), Next::Restart);
        }
        relock.quick_failures = MAX_REFUSED_RELOCKS;
        assert_eq!(decide(&relock), Next::Exit(REFUSED));
    }
}
