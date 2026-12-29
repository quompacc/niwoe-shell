//! What the shell asks of NIWOE's own compositor, handed over by another
//! thread one after the other. The bar never waits for an answer: what came
//! of it arrives as events.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, OnceLock};

type Order = Box<dyn FnOnce(&Path) + Send>;

static WORKER: OnceLock<Mutex<Sender<(PathBuf, Order)>>> = OnceLock::new();

/// Whether it will be done; `order` gets the compositor's socket.
pub(in crate::wayland) fn hand_over(
    path: PathBuf,
    order: impl FnOnce(&Path) + Send + 'static,
) -> bool {
    let sender = WORKER.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<(PathBuf, Order)>();
        let worker = std::thread::Builder::new().name("niwoe-orders".into());
        let started = worker.spawn(move || {
            for (path, order) in rx {
                order(&path);
            }
        });
        if let Err(error) = started {
            tracing::warn!("no thread for the compositor: {error}");
        }
        Mutex::new(tx)
    });
    let Ok(sender) = sender.lock() else {
        return false;
    };
    sender.send((path, Box::new(order))).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders_are_carried_out_in_their_order() {
        let (tx, rx) = mpsc::channel();
        for n in 0..20 {
            let tx = tx.clone();
            assert!(hand_over("socket".into(), move |path| {
                let _ = tx.send((n, path.to_owned()));
            }));
        }
        let done: Vec<_> = rx.iter().take(20).map(|(n, _)| n).collect();
        assert_eq!(done, (0..20).collect::<Vec<_>>());
    }
}
