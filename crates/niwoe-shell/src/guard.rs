//! When the shell's guard starts the shell again (`niwoe-guard` runs it).
//!
//! A crash (a panic, a protocol error, a fatal signal) restarts the shell,
//! so the session gets its bar back; windows are not affected either way.
//! A shell that ends normally, is asked to stop (SIGTERM, SIGINT, SIGHUP)
//! or never got its surfaces up (no compositor) is not restarted, nor one
//! that keeps crashing right after its start.

use niwoe_guard::{Ended, Next};

/// Quick crashes in a row after which the guard gives up.
const MAX_QUICK_FAILURES: u32 = 5;

pub(crate) fn decide(ended: &Ended) -> Next {
    let code = ended.exit_code();
    if ended.code == Some(0) || ended.stopped_on_request() || !ended.reported {
        return Next::Exit(code);
    }
    if ended.quick_failures >= MAX_QUICK_FAILURES {
        tracing::error!("niwoe-shell crashed {MAX_QUICK_FAILURES} times in a row; giving up");
        return Next::Exit(code);
    }
    Next::Restart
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
    fn a_shell_that_never_came_up_is_not_restarted() {
        let ended = Ended {
            code: Some(1),
            ..Ended::default()
        };
        assert_eq!(decide(&ended), Next::Exit(1));
    }

    #[test]
    fn repeated_quick_crashes_give_up() {
        let mut ended = up(Some(1), None);
        ended.quick_failures = MAX_QUICK_FAILURES - 1;
        assert_eq!(decide(&ended), Next::Restart);
        ended.quick_failures = MAX_QUICK_FAILURES;
        assert_eq!(decide(&ended), Next::Exit(1));
    }
}
