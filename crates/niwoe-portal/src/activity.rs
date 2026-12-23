//! When the portal may end: a minute after the last call finished.
//!
//! Every portal call counts while it runs (a dialog stays open as long as
//! its call), so "idle" means no dialog and no call. Same pattern as
//! niwoe-pkgd: a plain thread waits on a condition variable, nothing polls.
//! What was copied in a dialog counts too: it would be gone with the portal.

use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Idle time after which the portal gives up its name and ends.
pub const IDLE_EXIT: Duration = Duration::from_secs(60);

#[derive(Debug)]
pub struct Activity {
    state: Mutex<State>,
    changed: Condvar,
}

#[derive(Debug)]
struct State {
    calls: usize,
    last: Instant,
}

impl Default for Activity {
    fn default() -> Self {
        Self {
            state: Mutex::new(State {
                calls: 0,
                last: Instant::now(),
            }),
            changed: Condvar::new(),
        }
    }
}

/// Held while a call runs.
pub struct Busy<'a>(&'a Activity);

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0.update(|s| s.calls = s.calls.saturating_sub(1));
    }
}

/// The same without a borrow: for as long as the clipboard is ours.
pub struct Held(Arc<Activity>);

impl Drop for Held {
    fn drop(&mut self) {
        self.0.update(|s| s.calls = s.calls.saturating_sub(1));
    }
}

impl Activity {
    pub fn hold(self: &Arc<Self>) -> Held {
        self.update(|s| s.calls += 1);
        Held(Arc::clone(self))
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn update(&self, f: impl FnOnce(&mut State)) {
        let mut state = self.lock();
        f(&mut state);
        state.last = Instant::now();
        drop(state);
        self.changed.notify_all();
    }

    pub fn begin(&self) -> Busy<'_> {
        self.update(|s| s.calls += 1);
        Busy(self)
    }

    /// Block until nothing ran for `idle`.
    pub fn wait_idle(&self, idle: Duration) {
        let mut state = self.lock();
        loop {
            if state.calls > 0 {
                state = self.changed.wait(state).unwrap_or_else(|e| e.into_inner());
                continue;
            }
            let quiet = state.last.elapsed();
            if quiet >= idle {
                return;
            }
            state = self
                .changed
                .wait_timeout(state, idle - quiet)
                .map(|(s, _)| s)
                .unwrap_or_else(|e| e.into_inner().0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_waits_for_running_calls() {
        let activity = Arc::new(Activity::default());
        let busy = activity.begin();
        let waiter = {
            let activity = activity.clone();
            std::thread::spawn(move || {
                activity.wait_idle(Duration::from_millis(30));
                Instant::now()
            })
        };
        std::thread::sleep(Duration::from_millis(80));
        let released = Instant::now();
        drop(busy);
        let ended = waiter.join().unwrap();
        assert!(ended >= released + Duration::from_millis(30));
    }
}
