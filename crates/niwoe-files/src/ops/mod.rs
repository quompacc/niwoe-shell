//! What is done to files: copying, moving, throwing away, bringing back.
//! Every task runs on a thread of its own and tells the window how far it
//! is; a question stops only that task.

mod archive;
mod place;
mod remove;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use niwoe_folder::{format, name, trash};
use niwoe_i18n::t;

pub use archive::Secret;

/// How often a task reports.
const REPORT: Duration = Duration::from_millis(100);

#[derive(Debug, Clone, PartialEq)]
pub enum Task {
    Copy {
        items: Vec<PathBuf>,
        to: PathBuf,
    },
    Move {
        items: Vec<PathBuf>,
        to: PathBuf,
    },
    Trash(Vec<PathBuf>),
    /// For good.
    Delete(Vec<PathBuf>),
    /// Out of the trash, to where they were.
    Restore(Vec<PathBuf>),
    /// Everything in the trash, for good.
    Empty,
    Rename {
        from: PathBuf,
        to: PathBuf,
    },
    Folder(PathBuf),
    /// An empty file.
    File(PathBuf),
    /// `own`: into a folder named after the archive.
    Extract {
        archives: Vec<PathBuf>,
        to: PathBuf,
        own: bool,
    },
    /// Into a new archive; its ending says the kind.
    Pack {
        items: Vec<PathBuf>,
        to: PathBuf,
        password: Option<Secret>,
    },
    Undo(Undo),
}

/// What takes a task back.
#[derive(Debug, Clone, PartialEq)]
pub enum Undo {
    /// Where each thing is now and where it was.
    Back(Vec<(PathBuf, PathBuf)>),
    /// Out of the trash again.
    Restore(Vec<PathBuf>),
    /// Into the trash: these did not exist before.
    Throw(Vec<PathBuf>),
    /// Remove the folder if nothing came into it.
    Folder(PathBuf),
}

/// What to do about something that is there already.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// Replace a file, merge a folder.
    Replace,
    KeepBoth,
    Skip,
    Cancel,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Copy)]
pub enum Clash {
    /// A file is where a file is to go.
    File,
    /// A folder where a folder is to go: they can be merged.
    Folder,
    /// A file and a folder: neither can take the other's place.
    Mixed,
}

/// Something is there already.
pub struct Question {
    pub clash: Clash,
    pub name: String,
    pub place: PathBuf,
    /// Size and date of what is there and of what comes.
    pub old: (u64, i64),
    pub new: (u64, i64),
    /// The answer, and whether it holds for all that follow.
    pub reply: mpsc::Sender<(Answer, bool)>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Progress {
    pub done: u64,
    /// Nothing yet: still counting, or not to be known.
    pub total: u64,
    /// What is being done right now.
    pub name: String,
    /// Bytes per second.
    pub speed: u64,
    /// It counts in hundredths, not bytes.
    pub percent: bool,
}

#[derive(Debug, Default, PartialEq)]
pub struct Outcome {
    pub undo: Option<Undo>,
    /// What is new, to be chosen in the list.
    pub made: Vec<PathBuf>,
    pub failed: Vec<(PathBuf, String)>,
    /// There is no trash where these are.
    pub no_trash: Vec<PathBuf>,
    pub cancelled: bool,
}

pub enum Event {
    Progress(u32, Progress),
    Ask(u32, Question),
    /// The archive of this name needs a password; `true`: the last one was
    /// wrong. Nothing for an answer cancels.
    Password(String, bool, mpsc::Sender<Option<Secret>>),
    Done(u32, Outcome),
}

/// Start `task`; setting the flag stops it.
pub fn start(id: u32, task: Task, tell: impl Fn(Event) + Send + 'static) -> Arc<AtomicBool> {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&stop);
    let work = move || {
        let mut run = Run::new(id, flag, &tell);
        run.task(task);
        let outcome = run.outcome();
        tell(Event::Done(id, outcome));
    };
    if let Err(e) = std::thread::Builder::new().name("task".into()).spawn(work) {
        tracing::error!("task not started: {e}");
    }
    stop
}

/// A failure in the user's words.
pub fn reason(e: &io::Error) -> String {
    match e.raw_os_error() {
        Some(libc::ENOSPC | libc::EDQUOT) => t!("There is no room left.").into(),
        Some(libc::EROFS) => t!("The drive is read-only.").into(),
        Some(libc::EBUSY) => t!("It is in use.").into(),
        Some(libc::ENAMETOOLONG) => t!("The name is too long.").into(),
        Some(libc::EFBIG) => t!("The file is too large for this drive.").into(),
        Some(libc::EIO | libc::ENODEV | libc::ENXIO | libc::ESTALE) => {
            t!("The drive no longer answers.").into()
        }
        _ => match e.kind() {
            io::ErrorKind::PermissionDenied => t!("Access is not allowed.").into(),
            io::ErrorKind::NotFound => t!("It no longer exists.").into(),
            io::ErrorKind::AlreadyExists => t!("The name is already taken.").into(),
            _ => e.to_string(),
        },
    }
}

/// One task at work.
struct Run<'a> {
    id: u32,
    stop: Arc<AtomicBool>,
    tell: &'a dyn Fn(Event),
    out: Outcome,
    progress: Progress,
    told: Option<Instant>,
    /// When and at how many bytes the speed was last taken.
    paced: (Instant, u64),
    /// Answers that hold for everything.
    settled: HashMap<Clash, Answer>,
    /// What was moved: now, before.
    moved: Vec<(PathBuf, PathBuf)>,
    /// What was copied for the thing being moved, the inner before the outer.
    copied: Vec<place::Copied>,
    /// The folder the copy under way made first.
    begun: Option<PathBuf>,
}

impl<'a> Run<'a> {
    fn new(id: u32, stop: Arc<AtomicBool>, tell: &'a dyn Fn(Event)) -> Run<'a> {
        Run {
            id,
            stop,
            tell,
            out: Outcome::default(),
            progress: Progress::default(),
            told: None,
            paced: (Instant::now(), 0),
            settled: HashMap::new(),
            moved: Vec::new(),
            copied: Vec::new(),
            begun: None,
        }
    }

    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    fn fail(&mut self, path: &Path, e: &io::Error) {
        tracing::warn!(?path, "file task: {e}");
        self.out.failed.push((path.to_owned(), reason(e)));
    }

    fn fail_with(&mut self, path: &Path, text: impl Into<String>) {
        self.out.failed.push((path.to_owned(), text.into()));
    }

    fn at(&mut self, path: &Path) {
        self.progress.name.clear();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        self.progress.name.push_str(&name);
        self.report();
    }

    fn report(&mut self) {
        if self.told.is_some_and(|at| at.elapsed() < REPORT) {
            return;
        }
        self.told = Some(Instant::now());
        let (at, before) = self.paced;
        let secs = at.elapsed().as_secs_f64();
        if secs >= 1.0 {
            self.progress.speed = (self.progress.done.saturating_sub(before) as f64 / secs) as u64;
            self.paced = (Instant::now(), self.progress.done);
        }
        (self.tell)(Event::Progress(self.id, self.progress.clone()));
    }

    fn task(&mut self, task: Task) {
        match task {
            Task::Copy { items, to } => self.place_all(&items, &to, false),
            Task::Move { items, to } => self.place_all(&items, &to, true),
            Task::Trash(items) => self.trash_all(&items),
            Task::Delete(items) => self.delete_all(&items),
            Task::Restore(items) => self.restore_all(&items),
            Task::Empty => {
                let all: Vec<PathBuf> = trash::list().into_iter().map(|t| t.stored).collect();
                self.delete_all(&all);
            }
            Task::Rename { from, to } => match niwoe_sys::rename::new(&from, &to) {
                Ok(()) => {
                    self.out.made.push(to.clone());
                    self.moved.push((to, from));
                }
                Err(e) => self.fail(&from, &e),
            },
            Task::Folder(path) => match std::fs::create_dir(&path) {
                Ok(()) => {
                    self.out.made.push(path.clone());
                    self.out.undo = Some(Undo::Folder(path));
                }
                Err(e) => self.fail(&path, &e),
            },
            Task::File(path) => match std::fs::File::create_new(&path) {
                Ok(_) => {
                    self.out.made.push(path.clone());
                    self.out.undo = Some(Undo::Throw(vec![path]));
                }
                Err(e) => self.fail(&path, &e),
            },
            Task::Extract { archives, to, own } => self.extract_all(&archives, &to, own),
            Task::Pack {
                items,
                to,
                password,
            } => self.pack(&items, &to, password),
            Task::Undo(undo) => {
                self.undo(undo);
                // Taking back is not itself taken back.
                self.moved.clear();
                self.out.undo = None;
            }
        }
    }

    fn undo(&mut self, undo: Undo) {
        match undo {
            Undo::Back(pairs) => {
                // The last first: a folder made on the way goes last.
                for (now, was) in pairs.into_iter().rev() {
                    if self.stopped() {
                        break;
                    }
                    self.bring(&now, &was);
                }
            }
            Undo::Restore(stored) => self.restore_all(&stored),
            Undo::Throw(paths) => {
                self.trash_all(&paths);
                // A drive without a trash: the copies stay, nothing of the
                // user's is deleted for good unasked.
                for path in std::mem::take(&mut self.out.no_trash) {
                    self.fail_with(&path, t!("There is no trash on this drive."));
                }
            }
            Undo::Folder(path) => {
                if let Err(e) = std::fs::remove_dir(&path) {
                    self.fail(&path, &e);
                }
            }
        }
    }

    fn outcome(mut self) -> Outcome {
        self.out.cancelled |= self.stopped();
        if self.out.undo.is_none() && !self.moved.is_empty() {
            self.out.undo = Some(Undo::Back(self.moved));
        }
        self.out
    }

    /// Ask about `target`, unless the answer is known.
    fn ask(&mut self, clash: Clash, from: &Path, target: &Path) -> Answer {
        if let Some(answer) = self.settled.get(&clash) {
            return *answer;
        }
        let facts = |path: &Path| {
            use std::os::unix::fs::MetadataExt;
            std::fs::symlink_metadata(path).map_or((0, 0), |m| (m.len(), m.mtime()))
        };
        let (reply, answer) = mpsc::channel();
        let question = Question {
            clash,
            name: target
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            place: target.parent().unwrap_or(target).to_owned(),
            old: facts(target),
            new: facts(from),
            reply,
        };
        (self.tell)(Event::Ask(self.id, question));
        // The window is gone: nobody answers any more.
        let (answer, all) = answer.recv().unwrap_or((Answer::Cancel, false));
        self.paced = (Instant::now(), self.progress.done);
        if answer == Answer::Cancel {
            self.stop.store(true, Ordering::Relaxed);
        } else if all {
            self.settled.insert(clash, answer);
        }
        answer
    }
}

/// Whether there is anything at `path`, a broken link too.
pub fn exists(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}

/// The next free name beside `target`.
fn free(target: &Path) -> PathBuf {
    let dir = target.parent().unwrap_or(target);
    let name = target.file_name().unwrap_or_default().to_string_lossy();
    dir.join(name::keep_both(&name, |n| exists(&dir.join(n))))
}

/// "12 MB von 3,4 GB · 80 MB/s · noch 40 s".
pub fn written(p: &Progress) -> String {
    if p.total == 0 {
        return String::new();
    }
    if p.percent {
        return t!("{percent}%", percent = p.done);
    }
    let (done, total) = (format::size(p.done), format::size(p.total));
    let mut text = t!("{done} of {total}", done = done, total = total);
    if let Some(secs) = p.total.saturating_sub(p.done).checked_div(p.speed) {
        text.push_str(&t!(" · {speed}/s", speed = format::size(p.speed)));
        text.push_str(&match secs {
            0..5 => String::new(),
            5..90 => t!(" · {count} s left", count = secs),
            90..5400 => t!(" · {count} min left", count = (secs + 30) / 60),
            _ => t!(" · {count} h left", count = (secs + 1800) / 3600),
        });
    }
    text
}
