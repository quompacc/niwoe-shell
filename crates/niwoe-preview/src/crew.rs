//! Threads for work on files and folders. A server that went away can hold
//! up a thread for as long as it stays away; the work of others must not
//! wait for that, so another thread takes over.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// How a crew works.
pub struct Rule {
    pub name: &'static str,
    /// So many threads are kept and share the work.
    pub usual: usize,
    /// More come only when all of them have been busy with one thing for
    /// so long,
    pub patience: Duration,
    /// and never more than this.
    pub most: usize,
    /// What was asked last goes first.
    pub newest_first: bool,
}

/// What one thread does with each piece of work.
pub type Hand<T> = Box<dyn FnMut(T)>;

pub struct Crew<T> {
    shared: Arc<Shared<T>>,
}

struct Shared<T> {
    rule: Rule,
    hand: Box<dyn Fn() -> Hand<T> + Send + Sync>,
    state: Mutex<State<T>>,
    wake: Condvar,
}

struct State<T> {
    waiting: VecDeque<T>,
    idle: usize,
    /// Since when each of the others is at its work.
    busy: Vec<(u64, Instant)>,
    count: u64,
    closed: bool,
}

impl<T> Shared<T> {
    fn state(&self) -> MutexGuard<'_, State<T>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<T: Send + 'static> Crew<T> {
    /// `hand` is asked once in each thread.
    pub fn new(rule: Rule, hand: impl Fn() -> Hand<T> + Send + Sync + 'static) -> Crew<T> {
        let state = State {
            waiting: VecDeque::new(),
            idle: 0,
            busy: Vec::new(),
            count: 0,
            closed: false,
        };
        Crew {
            shared: Arc::new(Shared {
                rule,
                hand: Box::new(hand),
                state: Mutex::new(state),
                wake: Condvar::new(),
            }),
        }
    }

    pub fn send(&self, work: T) {
        let rule = &self.shared.rule;
        let mut state = self.shared.state();
        state.waiting.push_back(work);
        if state.waiting.len() <= state.idle {
            return self.shared.wake.notify_one();
        }
        let threads = state.idle + state.busy.len();
        let stuck = || state.busy.iter().all(|b| b.1.elapsed() >= rule.patience);
        if threads >= rule.most || (threads >= rule.usual && !stuck()) {
            return self.shared.wake.notify_one();
        }
        state.count += 1;
        let id = state.count;
        // It counts from now on, not only once it runs.
        state.busy.push((id, Instant::now()));
        let shared = Arc::clone(&self.shared);
        let started = std::thread::Builder::new()
            .name(rule.name.into())
            .spawn(move || run(&shared, id));
        if let Err(e) = started {
            tracing::warn!("{}: {e}", rule.name);
            state.busy.retain(|b| b.0 != id);
        }
    }
}

impl<T> Drop for Crew<T> {
    fn drop(&mut self) {
        let mut state = self.shared.state();
        state.closed = true;
        state.waiting.clear();
        self.shared.wake.notify_all();
    }
}

fn run<T>(shared: &Shared<T>, id: u64) {
    let mut hand = (shared.hand)();
    while let Some(work) = next(shared, id) {
        let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| hand(work)));
        if done.is_err() {
            // The panic itself is in the log. The next work starts anew.
            hand = (shared.hand)();
        }
    }
}

fn next<T>(shared: &Shared<T>, id: u64) -> Option<T> {
    let mut state = shared.state();
    state.busy.retain(|b| b.0 != id);
    loop {
        if state.closed {
            return None;
        }
        let work = if shared.rule.newest_first {
            state.waiting.pop_back()
        } else {
            state.waiting.pop_front()
        };
        if work.is_some() {
            state.busy.push((id, Instant::now()));
            return work;
        }
        if state.idle >= shared.rule.usual {
            return None;
        }
        state.idle += 1;
        state = shared
            .wake
            .wait(state)
            .unwrap_or_else(PoisonError::into_inner);
        state.idle -= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    const LONG: Duration = Duration::from_secs(10);

    fn rule(usual: usize, most: usize, patience: Duration) -> Rule {
        Rule {
            name: "test",
            usual,
            patience,
            most,
            newest_first: false,
        }
    }

    #[test]
    fn work_that_never_ends_does_not_hold_up_the_rest() {
        let (out, seen) = mpsc::channel();
        let (go, gate) = mpsc::channel::<()>();
        let gate = Arc::new(Mutex::new(gate));
        let crew = Crew::new(rule(1, 4, Duration::ZERO), move || {
            let (out, gate) = (out.clone(), Arc::clone(&gate));
            Box::new(move |n: u32| {
                if n == 0 {
                    let _ = gate.lock().unwrap().recv();
                }
                out.send(n).unwrap();
            })
        });
        for n in 0..5 {
            crew.send(n);
        }
        let mut first: Vec<u32> = (0..4).map(|_| seen.recv_timeout(LONG).unwrap()).collect();
        first.sort_unstable();
        assert_eq!(first, [1, 2, 3, 4]);
        go.send(()).unwrap();
        assert_eq!(seen.recv_timeout(LONG), Ok(0));
    }

    #[test]
    fn a_panic_costs_only_its_own_work() {
        let (out, seen) = mpsc::channel();
        let crew = Crew::new(rule(1, 1, LONG), move || {
            let out = out.clone();
            Box::new(move |n: u32| {
                assert!(n != 1, "on purpose");
                out.send(n).unwrap();
            })
        });
        (0..4).for_each(|n| crew.send(n));
        let all: Vec<u32> = (0..3).map(|_| seen.recv_timeout(LONG).unwrap()).collect();
        assert_eq!(all, [0, 2, 3]);
        // All of its threads end with it.
        drop(crew);
        assert!(seen.recv_timeout(LONG).is_err());
    }
}
