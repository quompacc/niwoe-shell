//! Asking the disk something that must not take long: the folder can lie on
//! a server that went away, and then nobody ever answers.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// Longer than any disk that is there needs for a name.
const PATIENCE: Duration = Duration::from_millis(250);

/// Paths nobody has answered for yet: not asked again until then.
static SILENT: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());

fn silent() -> MutexGuard<'static, BTreeSet<PathBuf>> {
    SILENT.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What `ask` says of `path`; `None` when that takes too long.
pub fn ask<T: Send + 'static>(
    path: &Path,
    ask: impl FnOnce(&Path) -> T + Send + 'static,
) -> Option<T> {
    if silent().contains(path) {
        return None;
    }
    let (say, said) = mpsc::channel();
    let own = path.to_owned();
    let asking = std::thread::Builder::new().name("ask".into());
    let asked = asking.spawn(move || {
        let answer = ask(&own);
        let mut silent = silent();
        let _ = say.send(answer);
        silent.remove(&own);
    });
    if let Err(e) = asked {
        tracing::warn!("ask: {e}");
        return None;
    }
    if let Ok(answer) = said.recv_timeout(PATIENCE) {
        return Some(answer);
    }
    let mut silent = silent();
    // It may have come at the last moment.
    let late = said.try_recv().ok();
    if late.is_none() {
        silent.insert(path.to_owned());
    }
    late
}

/// Whether there is a folder at `path`; `None`: its server does not answer.
pub fn is_dir(path: &Path) -> Option<bool> {
    ask(path, Path::is_dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_does_not_answer_is_not_waited_for() {
        let path = Path::new("/gibt/es/nicht/still");
        let (go, gate) = mpsc::channel::<()>();
        let (end, ended) = mpsc::channel();
        let slow = move |_: &Path| {
            let _ = gate.recv();
            end.send(()).unwrap();
        };
        assert_eq!(ask(path, slow), None);
        // Known by now: no second thread.
        assert_eq!(ask(path, |_| panic!("asked again")), None);
        assert_eq!(is_dir(Path::new("/")), Some(true));
        go.send(()).unwrap();
        ended.recv().unwrap();
        while silent().contains(path) {
            std::thread::yield_now();
        }
        assert_eq!(is_dir(path), Some(false));
    }
}
