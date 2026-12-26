//! The preview threads: decode images, read text starts and look up
//! thumbnails, apart from the file worker so a large photo never holds up
//! a listing or a search. Requests of an old listing are dropped unread;
//! the newest requests go first.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use smithay_client_toolkit::reexports::calloop::channel::Sender;

use super::crew::{Crew, Rule};
use super::preview;
use super::worker::Done;

pub struct Request {
    pub window: u32,
    /// The listing the request belongs to; dropped once `latest` moved on.
    pub generation: u64,
    pub latest: Arc<AtomicU64>,
    /// The window side's key of the file (path, time and size together).
    pub key: u64,
    pub path: PathBuf,
    pub mime: Arc<str>,
    pub mtime: i64,
    pub size: u64,
    /// The box the image has to fit.
    pub px: u32,
}

/// Photos are decoded on this many cores: a folder of them fills quickly,
/// and the memory for it stays within bounds. More only when all of them
/// wait for a server that is gone.
const THREADS: usize = 3;
const MOST: usize = 12;
const PATIENCE: Duration = Duration::from_secs(15);

pub struct Previewer(Crew<Request>);

impl Previewer {
    pub fn spawn(done: Sender<Done>) -> Previewer {
        let rule = Rule {
            name: "previews",
            usual: THREADS,
            patience: PATIENCE,
            most: MOST,
            newest_first: true,
        };
        // A sender cannot be shared by threads, only given to them.
        let done = std::sync::Mutex::new(done);
        Previewer(Crew::new(rule, move || {
            let done = done
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone();
            Box::new(move |request| make(request, &done))
        }))
    }

    pub fn send(&self, request: Request) {
        self.0.send(request);
    }
}

fn make(r: Request, done: &Sender<Done>) {
    if r.latest.load(Ordering::Relaxed) != r.generation {
        return;
    }
    let made = || preview::make(&r.path, &r.mime, r.mtime, r.size, r.px);
    // A file that breaks a decoder has no preview; it is not asked again.
    let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(made));
    let _ = done.send(Done::Preview {
        window: r.window,
        key: r.key,
        px: r.px,
        preview: made.unwrap_or(preview::Preview::None),
    });
}
