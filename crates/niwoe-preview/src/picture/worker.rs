//! Reading and scaling happen on a thread of their own; the window never
//! waits for a file. Of several pictures asked for, only the last is read.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc};

use smithay_client_toolkit::reexports::calloop::channel::Sender;

use crate::picture::decode::{self, Picture};
use crate::picture::folder;
use crate::picture::raster::Raster;
use crate::picture::view::{Room, View};

pub enum Job {
    /// List the pictures beside a file or in a folder.
    List(PathBuf),
    Load {
        path: PathBuf,
        room: Room,
        ticket: u64,
    },
    Turn {
        picture: Picture,
        room: Room,
        ticket: u64,
    },
    /// The picture at the size the window has now.
    Fit {
        raster: Arc<Raster>,
        size: (u32, u32),
        ticket: u64,
    },
}

pub enum Done {
    /// The pictures and which one is first.
    List(Vec<PathBuf>, usize),
    /// The picture, the window for it and the picture at that size.
    Picture {
        ticket: u64,
        picture: Option<(Picture, (i32, i32), Option<Raster>)>,
    },
    Fit {
        ticket: u64,
        raster: Raster,
    },
}

pub struct Worker {
    jobs: mpsc::Sender<Job>,
    /// The ticket of the picture wanted now.
    wanted: Arc<AtomicU64>,
}

impl Worker {
    pub fn spawn(done: Sender<Done>) -> std::io::Result<Worker> {
        let (jobs, todo) = mpsc::channel();
        let wanted = Arc::new(AtomicU64::new(0));
        let latest = Arc::clone(&wanted);
        std::thread::Builder::new()
            .name("picture-files".into())
            .spawn(move || {
                for job in todo {
                    if let Some(result) = run(job, &latest) {
                        if done.send(result).is_err() {
                            break;
                        }
                    }
                }
            })?;
        Ok(Worker { jobs, wanted })
    }

    /// A ticket for a new picture; older ones are not read any more.
    pub fn ticket(&self) -> u64 {
        self.wanted.fetch_add(1, Ordering::Relaxed) + 1
    }

    pub fn send(&self, job: Job) {
        let _ = self.jobs.send(job);
    }
}

fn run(job: Job, wanted: &AtomicU64) -> Option<Done> {
    let current = |ticket: u64| wanted.load(Ordering::Relaxed) == ticket;
    match job {
        Job::List(path) => {
            let (files, at) = folder::from(&path);
            Some(Done::List(files, at))
        }
        Job::Load { path, room, ticket } => current(ticket).then(|| {
            let started = std::time::Instant::now();
            let picture = decode::load(&path).map(|p| ready(p, room));
            tracing::info!(
                ms = started.elapsed().as_millis() as u64,
                ok = picture.is_some(),
                "picture read"
            );
            Done::Picture { ticket, picture }
        }),
        Job::Turn {
            picture,
            room,
            ticket,
        } => current(ticket).then(|| Done::Picture {
            ticket,
            picture: Some(ready(picture.turned(), room)),
        }),
        Job::Fit {
            raster,
            size,
            ticket,
        } => current(ticket).then(|| Done::Fit {
            ticket,
            raster: raster.scaled(size.0, size.1),
        }),
    }
}

/// The window for `picture` and the picture as it will lie in it.
fn ready(picture: Picture, room: Room) -> (Picture, (i32, i32), Option<Raster>) {
    let window = room.window(picture.natural(room.scale));
    let first = &picture.frames[0].raster;
    let view = View::new((first.w, first.h), window, room.scale);
    let fitted = (picture.frames.len() == 1)
        .then(|| fitting(&view))
        .flatten()
        .map(|(w, h)| first.scaled(w, h));
    (picture, window, fitted)
}

/// The screen pixels the whole picture takes when it is shown smaller than
/// it is; `None` when its own pixels serve.
pub fn fitting(view: &View) -> Option<(u32, u32)> {
    if view.zoomed() || view.factor() >= 1.0 {
        return None;
    }
    let (_, _, w, h) = view.placed().area;
    let len = |v: i32| ((f64::from(v) * view.scale).round() as u32).max(1);
    Some((len(w), len(h)))
}
