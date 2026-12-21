//! The preview thread: decodes images, reads text starts and looks up
//! thumbnails, apart from the file worker so a large photo never holds up
//! a listing or a search. Requests of an old listing are dropped unread;
//! the newest requests go first.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc};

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

pub struct Previewer {
    jobs: mpsc::Sender<Request>,
}

impl Previewer {
    pub fn spawn(done: Sender<Done>) -> std::io::Result<Previewer> {
        let (jobs, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("portal-preview".into())
            .spawn(move || run(&rx, &done))?;
        Ok(Previewer { jobs })
    }

    pub fn send(&self, request: Request) {
        if self.jobs.send(request).is_err() {
            tracing::warn!("preview thread is gone");
        }
    }
}

fn run(rx: &mpsc::Receiver<Request>, done: &Sender<Done>) {
    let mut queue: Vec<Request> = Vec::new();
    loop {
        if queue.is_empty() {
            match rx.recv() {
                Ok(r) => queue.push(r),
                Err(_) => return,
            }
        }
        queue.extend(rx.try_iter());
        // Newest first: what the user looks at now.
        let Some(r) = queue.pop() else { continue };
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
