//! What the service is busy with, so it can end itself when idle.

use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::service::lock;

/// Counts calls in flight and running work; ends the process when idle.
#[derive(Default)]
pub struct Activity {
    state: Mutex<ActivityState>,
    changed: Condvar,
}

struct ActivityState {
    calls: usize,
    job: bool,
    last: Instant,
}

impl Default for ActivityState {
    fn default() -> Self {
        Self {
            calls: 0,
            job: false,
            last: Instant::now(),
        }
    }
}

pub struct CallGuard<'a>(&'a Activity);

impl Drop for CallGuard<'_> {
    fn drop(&mut self) {
        self.0.update(|s| s.calls = s.calls.saturating_sub(1));
    }
}

impl Activity {
    fn update(&self, f: impl FnOnce(&mut ActivityState)) {
        {
            let mut s = lock(&self.state);
            f(&mut s);
            s.last = Instant::now();
        }
        self.changed.notify_all();
    }

    pub fn call(&self) -> CallGuard<'_> {
        self.update(|s| s.calls += 1);
        CallGuard(self)
    }

    pub fn job(&self, running: bool) {
        self.update(|s| s.job = running);
    }

    /// Blocks until the service has been idle for `idle`.
    pub fn wait_idle(&self, idle: Duration) {
        let mut guard = lock(&self.state);
        loop {
            let busy = guard.calls > 0 || guard.job;
            let left = idle.saturating_sub(guard.last.elapsed());
            if !busy && left.is_zero() {
                return;
            }
            let wait = if busy { idle } else { left };
            guard = match self.changed.wait_timeout(guard, wait) {
                Ok((g, _)) => g,
                Err(e) => e.into_inner().0,
            };
        }
    }
}
