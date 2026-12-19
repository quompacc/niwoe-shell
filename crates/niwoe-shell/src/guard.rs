//! When the shell's guard starts the shell again (`niwoe-guard` runs it).
//!
//! A crash (a panic, a protocol error, a fatal signal) restarts the shell,
//! so the session gets its bar back; windows are not affected either way.
//! A shell that ends normally or is asked to stop (SIGTERM, SIGINT, SIGHUP)
//! is not restarted, nor a first start that never got its surfaces up (no
//! compositor, a broken setup): that would only spin. Once a shell has been
//! up, a restart that fails early (niri busy right after a crash) is just
//! another quick failure, and a shell that keeps crashing is started again
//! after growing pauses instead of leaving the session without a bar.
//! A shell that ended because the compositor is gone (the session ended,
//! niri quit) is final too: without niri there is nothing to come back to.

use std::time::Duration;

use niwoe_guard::{Ended, Next};

/// Exit code of a shell that found no compositor any more.
pub(crate) const NO_COMPOSITOR: u8 = 3;

/// Quick crashes in a row after which restarts slow down.
const MAX_QUICK_FAILURES: u32 = 5;
/// First and longest pause once restarts have slowed down.
const SLOW_PAUSE: Duration = Duration::from_secs(5);
const MAX_SLOW_PAUSE: Duration = Duration::from_secs(60);

pub(crate) fn decide(ended: &Ended) -> Next {
    let code = ended.exit_code();
    if ended.code == Some(0)
        || ended.code == Some(i32::from(NO_COMPOSITOR))
        || ended.stopped_on_request()
        || !ended.ever_reported
    {
        return Next::Exit(code);
    }
    if ended.quick_failures >= MAX_QUICK_FAILURES {
        let pause = slow_pause(ended.quick_failures - MAX_QUICK_FAILURES);
        tracing::error!(
            "niwoe-shell failed {} times in a row; trying again in {}s",
            ended.quick_failures,
            pause.as_secs()
        );
        return Next::RestartAfter(pause);
    }
    Next::Restart
}

/// 5 s, doubling with every further failure, at most 60 s.
fn slow_pause(beyond_limit: u32) -> Duration {
    SLOW_PAUSE
        .saturating_mul(1u32 << beyond_limit.min(8))
        .min(MAX_SLOW_PAUSE)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn up(code: Option<i32>, signal: Option<i32>) -> Ended {
        Ended {
            code,
            signal,
            reported: true,
            ever_reported: true,
            quick_failures: 0,
        }
    }

    #[test]
    fn a_crash_restarts_the_shell() {
        assert_eq!(decide(&up(Some(1), None)), Next::Restart);
        assert_eq!(decide(&up(Some(101), None)), Next::Restart);
        assert_eq!(decide(&up(None, Some(libc::SIGSEGV))), Next::Restart);
        assert_eq!(decide(&up(None, Some(libc::SIGKILL))), Next::Restart);
    }

    #[test]
    fn a_normal_end_or_a_stop_request_does_not() {
        assert_eq!(decide(&up(Some(0), None)), Next::Exit(0));
        assert_eq!(decide(&up(None, Some(libc::SIGTERM))), Next::Exit(1));
    }

    #[test]
    fn a_lost_compositor_ends_the_guard() {
        let code = Some(i32::from(NO_COMPOSITOR));
        assert_eq!(decide(&up(code, None)), Next::Exit(NO_COMPOSITOR));
        // Also when it is a restart that finds niri gone.
        let restart = Ended {
            reported: false,
            quick_failures: MAX_QUICK_FAILURES + 3,
            ..up(code, None)
        };
        assert_eq!(decide(&restart), Next::Exit(NO_COMPOSITOR));
    }

    #[test]
    fn a_shell_that_never_came_up_is_not_restarted() {
        let ended = Ended {
            code: Some(1),
            ..Ended::default()
        };
        assert_eq!(decide(&ended), Next::Exit(1));
    }

    #[test]
    fn a_restart_that_fails_before_coming_up_is_tried_again() {
        let ended = Ended {
            code: Some(1),
            reported: false,
            ever_reported: true,
            quick_failures: 1,
            signal: None,
        };
        assert_eq!(decide(&ended), Next::Restart);
        // A stop request still ends it.
        let stopped = Ended {
            code: None,
            signal: Some(libc::SIGTERM),
            ..ended
        };
        assert_eq!(decide(&stopped), Next::Exit(1));
    }

    #[test]
    fn repeated_quick_crashes_slow_down_but_never_give_up() {
        let mut ended = up(Some(1), None);
        ended.quick_failures = MAX_QUICK_FAILURES - 1;
        assert_eq!(decide(&ended), Next::Restart);
        let pauses: Vec<u64> = (0..7)
            .map(|extra| {
                ended.quick_failures = MAX_QUICK_FAILURES + extra;
                match decide(&ended) {
                    Next::RestartAfter(pause) => pause.as_secs(),
                    other => panic!("expected a slow restart, got {other:?}"),
                }
            })
            .collect();
        assert_eq!(pauses, [5, 10, 20, 40, 60, 60, 60]);
        ended.quick_failures = u32::MAX;
        assert_eq!(decide(&ended), Next::RestartAfter(MAX_SLOW_PAUSE));
    }
}
