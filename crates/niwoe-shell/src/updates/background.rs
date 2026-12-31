//! Looking for updates without being asked, so the bar can show its symbol.
//!
//! Called from the bar's clock, once a minute: no timer of its own, no
//! extra wake-up. Asks the service soon after the login, then every
//! [`EVERY`]; after a failure (no network yet, mirror down) again after
//! [`AGAIN`]. Installing in a terminal shows in the package database's
//! time: then what the symbol says is read anew.

use super::{CheckState, View};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

const EVERY: Duration = Duration::from_secs(6 * 60 * 60);
const AGAIN: Duration = Duration::from_secs(30 * 60);
/// pacman's directory of installed packages: one folder each, named with
/// its version, so every change touches it.
const PACKAGES: &str = "/var/lib/pacman/local";

#[derive(Debug, Default)]
struct Last {
    /// The last check of any kind began.
    asked: Option<SystemTime>,
    /// The package database when it began; a check does not change it.
    packages: Option<SystemTime>,
}

static LAST: Mutex<Last> = Mutex::new(Last {
    asked: None,
    packages: None,
});

/// A check begins, by itself or by the user.
pub(super) fn asked() {
    if let Ok(mut last) = LAST.lock() {
        *last = Last {
            asked: Some(SystemTime::now()),
            packages: changed(),
        };
    }
}

/// When a package was last installed, updated or removed.
fn changed() -> Option<SystemTime> {
    std::fs::metadata(PACKAGES).and_then(|m| m.modified()).ok()
}

/// Whether the package database is another than at the last call.
pub(super) fn packages_changed() -> bool {
    static SEEN: Mutex<Option<SystemTime>> = Mutex::new(None);
    let now = changed();
    SEEN.lock()
        .is_ok_and(|mut seen| std::mem::replace(&mut *seen, now) != now)
}

/// Once a minute: whether to look for updates now.
pub(super) fn due(view: &View) -> bool {
    LAST.lock()
        .is_ok_and(|last| decide(view, &last, SystemTime::now(), changed))
}

fn decide(
    view: &View,
    last: &Last,
    now: SystemTime,
    packages: impl Fn() -> Option<SystemTime>,
) -> bool {
    if view.running.is_some() {
        return false;
    }
    // A clock set back counts as long ago.
    let waited = |time: Duration| {
        last.asked
            .is_none_or(|at| now.duration_since(at).map_or(true, |since| since >= time))
    };
    match view.check {
        CheckState::Checking => false,
        CheckState::Idle => true,
        CheckState::Failed(_) => waited(AGAIN),
        CheckState::Ready if waited(EVERY) => true,
        // Without updates nothing on the bar could be out of date.
        CheckState::Ready if view.count() == 0 => false,
        CheckState::Ready => packages().is_some_and(|found| last.packages != Some(found)),
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Entry, Running};
    use super::*;

    fn view(check: CheckState, updates: usize) -> View {
        View {
            check,
            entries: vec![Entry::default(); updates],
            ..View::default()
        }
    }

    #[test]
    fn asks_after_the_login_then_every_six_hours_and_sooner_after_a_failure() {
        let start = SystemTime::now();
        let none = || None;
        let mut last = Last::default();
        assert!(decide(&view(CheckState::Idle, 0), &last, start, none));
        last.asked = Some(start);
        let at = |check: CheckState, minutes: u64| {
            let now = start + Duration::from_secs(minutes * 60);
            decide(&view(check, 0), &last, now, none)
        };
        assert!(!at(CheckState::Checking, 600));
        assert!(!at(CheckState::Ready, 359));
        assert!(at(CheckState::Ready, 360));
        assert!(!at(CheckState::Failed("network".into()), 29));
        assert!(at(CheckState::Failed("network".into()), 30));
        // The clock went back a day.
        let before = start - Duration::from_secs(86_400);
        assert!(decide(&view(CheckState::Ready, 0), &last, before, none));
    }

    #[test]
    fn packages_changed_elsewhere_are_noticed_and_never_during_a_run() {
        let start = SystemTime::now();
        let old = Some(start);
        let new = Some(start + Duration::from_secs(5));
        let last = Last {
            asked: Some(start),
            packages: old,
        };
        let some = view(CheckState::Ready, 3);
        assert!(!decide(&some, &last, start, || old));
        assert!(decide(&some, &last, start, || new));
        let mut running = some.clone();
        running.running = Some(Running::default());
        assert!(!decide(&running, &last, start, || new));
        let nothing = view(CheckState::Ready, 0);
        assert!(!decide(&nothing, &last, start, || new));
    }
}
