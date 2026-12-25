//! The preview threads: decode images, read text starts and look up
//! thumbnails, apart from the file worker so a large photo never holds up
//! a listing or a search. Requests of an old listing are dropped unread;
//! the newest requests go first.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};

use smithay_client_toolkit::reexports::calloop::channel::Sender;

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
/// and the memory for it stays within bounds.
const THREADS: usize = 3;

#[derive(Default)]
struct Queue {
    waiting: Vec<Request>,
    closed: bool,
}

type Shared = Arc<(Mutex<Queue>, Condvar)>;

pub struct Previewer {
    queue: Shared,
}

impl Previewer {
    pub fn spawn(done: Sender<Done>) -> std::io::Result<Previewer> {
        // Made first: should a thread fail to start, dropping it ends the
        // others.
        let previewer = Previewer {
            queue: Shared::default(),
        };
        for _ in 0..THREADS {
            let (queue, done) = (Arc::clone(&previewer.queue), done.clone());
            std::thread::Builder::new()
                .name("previews".into())
                .spawn(move || run(&queue, &done))?;
        }
        Ok(previewer)
    }

    pub fn send(&self, request: Request) {
        let (queue, wake) = &*self.queue;
        let mut queue = queue.lock().unwrap_or_else(PoisonError::into_inner);
        queue.waiting.push(request);
        wake.notify_one();
    }
}

impl Drop for Previewer {
    fn drop(&mut self) {
        let (queue, wake) = &*self.queue;
        queue.lock().unwrap_or_else(PoisonError::into_inner).closed = true;
        wake.notify_all();
    }
}

/// The newest request, as soon as there is one: what the user looks at
/// now. `None` when nobody asks any more.
fn next(shared: &Shared) -> Option<Request> {
    let (queue, wake) = &**shared;
    let mut queue = queue.lock().unwrap_or_else(PoisonError::into_inner);
    loop {
        if queue.closed {
            return None;
        }
        if let Some(r) = queue.waiting.pop() {
            return Some(r);
        }
        queue = wake.wait(queue).unwrap_or_else(PoisonError::into_inner);
    }
}

fn run(queue: &Shared, done: &Sender<Done>) {
    while let Some(r) = next(queue) {
        if r.latest.load(Ordering::Relaxed) != r.generation {
            continue;
        }
        let made = preview::make(&r.path, &r.mime, r.mtime, r.size, r.px);
        let sent = done.send(Done::Preview {
            window: r.window,
            key: r.key,
            px: r.px,
            preview: made,
        });
        if sent.is_err() {
            return;
        }
    }
}
