//! One operation from start to end: check for updates, update, install or
//! remove. Runs on a worker thread; the D-Bus side only sees the [`Sink`]
//! calls and the [`Outcome`].
//!
//! Order of a change: package database free → for an update the copy of the
//! index is refreshed → plan → protected packages → room on `/` and `/boot`
//! → download with the check of every signature → snapshot → the
//! transaction → the new kernel can start → restart marker → old snapshots
//! removed. When an update brings new keys, they go first: download,
//! snapshot, keys, then a new plan for the rest (`pacman.rs`).
//!
//! The snapshot comes after the download, so an attempt that fails or is
//! cancelled there costs no old snapshot.
//!
//! Cancel and time limits reach only the steps that change nothing:
//! refreshing, planning, the snapshot step and the download. The
//! transaction itself runs from its first moment without either: whether
//! pacman has started to unpack cannot be told in time from its output
//! (glibc buffers it in blocks), so the whole run counts as past the point
//! of no return. Because the download came first, the transaction normally
//! needs no network and ends soon.

use std::time::Duration;

pub use crate::pacman::{Kind, Tools};
use crate::parse::{self, Effect, ErrorKind, Planned};
use crate::runner::{self, Control, Flow, Program, Stop, Stream};
use crate::snapshot::Reason;
use crate::track::{Phase, Tracker};

const SYNC_LIMIT: Duration = Duration::from_secs(10 * 60);
const QUERY_LIMIT: Duration = Duration::from_secs(5 * 60);
/// Downloading a large update over a slow line.
const DOWNLOAD_LIMIT: Duration = Duration::from_secs(2 * 60 * 60);
/// Log lines one operation sends at most; the rest is counted.
const MAX_LOG_LINES: usize = 20_000;
/// Standard output kept for parsing (dry run, package list) per program.
const MAX_CAPTURE: usize = 8 << 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Operation {
    Check,
    /// Everything: Arch knows no updates of single packages.
    Update,
    Install(Vec<String>),
    Remove(Vec<String>),
    /// Back to the snapshot of this name.
    Rollback(String),
}

impl Operation {
    pub fn id(&self) -> &'static str {
        match self {
            Operation::Check => "check",
            Operation::Update => "update",
            Operation::Install(_) => "install",
            Operation::Remove(_) => "remove",
            Operation::Rollback(_) => "rollback",
        }
    }
}

pub trait Sink: Send + Sync {
    fn phase(&self, phase: Phase, cancellable: bool);
    fn progress(&self, fraction: f64, item: &str);
    fn log(&self, line: &str);
}

/// What the snapshot step needs; the system one is in `main.rs`.
pub trait Snapshots: Send + Sync {
    /// `Err` names the file system when it cannot snapshot.
    fn support(&self) -> Result<(), String>;
    /// Our snapshots, newest first.
    fn list(&self) -> Vec<String>;
    /// The system returned to a snapshot and waits for the restart.
    fn set_aside(&self) -> bool;
    fn free_bytes(&self) -> Option<u64>;
    /// Free bytes on `/boot`; `None` when it is no file system of its own.
    fn boot_free_bytes(&self) -> Option<u64>;
    /// Takes the snapshot and returns its name; removes nothing.
    fn take(&self, reason: Reason) -> Result<String, String>;
    /// Removes old snapshots down to `keep`, never `taken`; returns notes.
    fn prune(&self, keep: usize, taken: &str) -> Vec<String>;
    /// Removes the snapshot just taken, as nothing was changed after it.
    fn discard(&self, taken: &str) -> Result<(), String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub current: String,
    pub new: String,
    pub action: String,
    pub download: u64,
    pub effect: Effect,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Outcome {
    pub success: bool,
    /// Empty on success, `up-to-date`, or an error code (see docs).
    pub code: String,
    pub detail: String,
    pub snapshot: String,
    pub effect: Effect,
    pub changed: Vec<String>,
    pub entries: Vec<Entry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fail {
    pub code: &'static str,
    pub detail: String,
    /// The server no longer has the file.
    pub gone: bool,
}

impl Fail {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
            gone: false,
        }
    }
}

pub struct Job<'a> {
    pub tools: &'a Tools,
    pub snapshots: &'a dyn Snapshots,
    pub sink: &'a dyn Sink,
    pub control: &'a Control,
    logged: std::cell::Cell<usize>,
    /// A transaction was started: the system may have changed.
    begun: std::cell::Cell<bool>,
}

/// Outcome of one run of a program.
struct Ran {
    stdout: String,
    tracker: Tracker,
    finished: runner::Finished,
}

/// How a program may be stopped.
#[derive(Clone, Copy)]
enum Stoppable {
    /// By cancel and by this time limit.
    Yes(Duration),
    /// Never: it changes the system.
    No,
}

impl<'a> Job<'a> {
    pub fn new(
        tools: &'a Tools,
        snapshots: &'a dyn Snapshots,
        sink: &'a dyn Sink,
        control: &'a Control,
    ) -> Self {
        Self {
            tools,
            snapshots,
            sink,
            control,
            logged: std::cell::Cell::new(0),
            begun: std::cell::Cell::new(false),
        }
    }

    pub fn run(&self, op: &Operation) -> Outcome {
        let result = match op {
            Operation::Check => self.check().map(|entries| Outcome {
                success: true,
                entries,
                ..Outcome::default()
            }),
            Operation::Update => self.change(Kind::Update, &[]),
            Operation::Install(names) => self.change(Kind::Install, names),
            Operation::Remove(names) => self.change(Kind::Remove, names),
            Operation::Rollback(name) => self.rollback(name),
        };
        result.unwrap_or_else(|fail| Outcome {
            success: false,
            code: fail.code.to_string(),
            detail: fail.detail,
            ..Outcome::default()
        })
    }

    fn log(&self, line: &str) {
        let n = self.logged.get();
        if n < MAX_LOG_LINES {
            self.sink.log(line);
        } else if n == MAX_LOG_LINES {
            self.sink.log("… weitere Ausgabe ausgelassen");
        }
        self.logged.set(n + 1);
    }

    fn cancel_point(&self) -> Result<(), Fail> {
        if self.control.cancel_requested() {
            return Err(Fail::new("cancelled", ""));
        }
        Ok(())
    }

    /// Another pacman holds the package database: say so instead of waiting.
    fn database_free(&self) -> Result<(), Fail> {
        if crate::pacman::lock_held(&self.tools.lock()) {
            return Err(Fail::new(
                "locked",
                "the package database is locked by another pacman",
            ));
        }
        Ok(())
    }

    /// Runs `program`; logs its lines and follows them with a tracker.
    fn exec(
        &self,
        program: &Program,
        stoppable: Stoppable,
        tracker: Tracker,
        capture: bool,
    ) -> Result<Ran, Fail> {
        let mut tracker = tracker;
        let mut stdout = String::new();
        let unstoppable = Control::default();
        let (control, limit, cancellable) = match stoppable {
            Stoppable::Yes(limit) => (self.control, Some(limit), true),
            Stoppable::No => (&unstoppable, None, false),
        };
        let finished = runner::run(
            program,
            control,
            limit,
            &self.tools.output,
            |stream, line| {
                let step = tracker.feed(line, stream == Stream::Err);
                if capture && stream == Stream::Out {
                    if stdout.len() + line.len() < MAX_CAPTURE {
                        stdout.push_str(line);
                        stdout.push('\n');
                    }
                } else if step.log {
                    self.log(line);
                }
                if let Some(phase) = step.phase {
                    self.sink.phase(phase, cancellable && !tracker.committed);
                }
                if let Some((fraction, item)) = &step.progress {
                    self.sink.progress(*fraction, item);
                }
                if step.flow == Some(Flow::Committed) && step.phase.is_none() && cancellable {
                    // Tell the client at once that cancel is no longer possible.
                    self.sink.phase(Phase::Unpacking, false);
                }
                step.flow.unwrap_or(Flow::Continue)
            },
        )
        .map_err(|e| {
            Fail::new(
                "internal",
                format!("{} could not start: {e}", program.path.display()),
            )
        })?;
        Ok(Ran {
            stdout,
            tracker,
            finished,
        })
    }

    /// `Err` when the run did not end well, with the best explanation.
    fn verdict(ran: &Ran) -> Result<(), Fail> {
        if ran.tracker.locked {
            return Err(Fail::new(
                "locked",
                "the package database is locked by another pacman",
            ));
        }
        match ran.finished.stopped {
            Some(Stop::Cancelled) => return Err(Fail::new("cancelled", "")),
            Some(Stop::TimedOut) => return Err(Fail::new("timeout", "")),
            Some(Stop::Aborted) | None => {}
        }
        if ran.finished.success() {
            return Ok(());
        }
        if let Some((kind, text)) = ran.tracker.worst_error() {
            let mut fail = Fail::new(kind.code(), text.clone());
            fail.gone = *kind == ErrorKind::Gone;
            return Err(fail);
        }
        let detail = ran.tracker.last_err_line.clone().unwrap_or_else(|| {
            format!(
                "exit status {}",
                ran.finished
                    .status
                    .and_then(|s| s.code())
                    .map_or("?".to_string(), |c| c.to_string())
            )
        });
        Err(Fail::new(ErrorKind::Failed.code(), detail))
    }

    fn simple(
        &self,
        program: Program,
        stoppable: Stoppable,
        capture: bool,
    ) -> Result<String, Fail> {
        let ran = self.exec(&program, stoppable, Tracker::new(1, false), capture)?;
        Self::verdict(&ran)?;
        Ok(ran.stdout)
    }

    /// Refreshes the copy of the index; the system's stays as it is.
    fn refresh(&self) -> Result<(), Fail> {
        self.sink.phase(Phase::Refreshing, true);
        self.own_db()?;
        self.simple(self.tools.refresh(), Stoppable::Yes(SYNC_LIMIT), false)
            .map(|_| ())
    }

    /// Before every run with the copy: a cancelled one left its lock.
    fn own_db(&self) -> Result<(), Fail> {
        crate::pacman::prepare_own_db(self.tools)
            .map_err(|e| Fail::new("internal", format!("Paketverzeichnis: {e}")))
    }

    fn installed(&self) -> Result<Vec<(String, String)>, Fail> {
        let program = self.tools.installed();
        let out = self.simple(program, Stoppable::Yes(QUERY_LIMIT), true)?;
        Ok(parse::parse_installed(&out))
    }

    fn plan(&self, kind: Kind, names: &[String]) -> Result<Vec<Planned>, Fail> {
        if kind == Kind::Update {
            self.own_db()?;
        }
        let program = kind.plan(self.tools, names);
        let out = self.simple(program, Stoppable::Yes(QUERY_LIMIT), true)?;
        Ok(parse::parse_plan(&out))
    }

    fn check(&self) -> Result<Vec<Entry>, Fail> {
        self.refresh()?;
        self.cancel_point()?;
        self.sink.phase(Phase::Resolving, true);
        let installed = self.installed()?;
        Ok(self
            .plan(Kind::Update, &[])?
            .into_iter()
            .map(|p| {
                let current = installed.iter().find(|(name, _)| *name == p.name);
                Entry {
                    action: if current.is_some() {
                        "update"
                    } else {
                        "install"
                    }
                    .into(),
                    current: current.map(|(_, v)| v.clone()).unwrap_or_default(),
                    effect: parse::effect_of(&p.name),
                    name: p.name,
                    new: p.version,
                    download: p.size,
                }
            })
            .collect())
    }

    fn snapshot(&self, reason: Reason) -> Result<String, Fail> {
        if let Err(fs) = self.snapshots.support() {
            self.log(&format!(
                "Kein Snapshot: / liegt auf {fs}, nicht auf Btrfs."
            ));
            return Ok(String::new());
        }
        self.sink.phase(Phase::Snapshot, true);
        self.room_for_snapshot()?;
        let name = self
            .snapshots
            .take(reason)
            .map_err(|e| Fail::new("snapshot-failed", e))?;
        self.log(&format!("Snapshot angelegt: {name}"));
        Ok(name)
    }

    fn change(&self, kind: Kind, names: &[String]) -> Result<Outcome, Fail> {
        self.not_set_aside()?;
        self.database_free()?;
        match kind {
            Kind::Update => self.refresh()?,
            Kind::Install => self.nothing_pending()?,
            Kind::Remove => {}
        }
        self.cancel_point()?;
        self.sink.phase(Phase::Resolving, true);
        let plan = self.plan(kind, names)?;
        if kind == Kind::Install {
            self.exactly_these(names, &plan)?;
        }
        if plan.is_empty() {
            return Ok(Outcome {
                success: true,
                code: "up-to-date".into(),
                ..Outcome::default()
            });
        }
        Self::protect(kind, &plan)?;
        self.room_for_snapshot()?;
        self.room_for_kernels(&plan)?;
        let keys: Vec<String> = plan
            .iter()
            .map(|p| p.name.clone())
            .filter(|n| kind == Kind::Update && crate::pacman::KEYRINGS.contains(&n.as_str()))
            .collect();
        if keys.is_empty() {
            self.download(kind, names, plan.len())?;
        } else {
            self.log("Zuerst werden die Schlüssel der Paketquellen aktualisiert.");
            self.fetch(self.tools.download_keys(&keys), keys.len())?;
        }
        self.cancel_point()?;
        let mut snapshot = self.snapshot(kind.reason())?;
        // From here on the outcome always names the snapshot and what
        // changed, whatever fails.
        let mut changed = Vec::new();
        let fail = self
            .after_snapshot(kind, names, plan, &keys, &mut changed)
            .err();
        let effect = changed
            .iter()
            .map(|n| parse::effect_of(n))
            .max()
            .unwrap_or_default();
        if kind != Kind::Remove {
            if let Some(reason) = parse::restart_reason(&changed) {
                if let Err(e) = crate::marker::write(&self.tools.marker_dir, reason) {
                    self.log(&format!("Neustart-Hinweis nicht geschrieben: {e}"));
                }
            }
        }
        self.tidy_snapshots(&mut snapshot, fail.is_none());
        if fail.is_none() && kind == Kind::Update {
            self.remove_old_systems();
        }
        self.renew_boot_menu();
        Ok(Outcome {
            success: fail.is_none(),
            code: fail
                .as_ref()
                .map(|f| f.code.to_string())
                .unwrap_or_default(),
            detail: fail.map(|f| f.detail).unwrap_or_default(),
            snapshot,
            effect,
            changed,
            entries: Vec::new(),
        })
    }

    fn after_snapshot(
        &self,
        kind: Kind,
        names: &[String],
        mut plan: Vec<Planned>,
        keys: &[String],
        changed: &mut Vec<String>,
    ) -> Result<(), Fail> {
        self.cancel_point()?;
        if !keys.is_empty() {
            self.sink.phase(Phase::SelfUpdate, true);
            self.adopt()?;
            self.transact(self.tools.install_keys(keys), keys.len(), kind, changed)?;
            self.cancel_point()?;
            self.sink.phase(Phase::Resolving, true);
            plan = self.plan(kind, names)?;
            if plan.is_empty() {
                return Ok(());
            }
            self.download(kind, names, plan.len())?;
            self.cancel_point()?;
        }
        if kind == Kind::Update {
            self.adopt()?;
        }
        let begin = std::time::SystemTime::now();
        self.transact(kind.program(self.tools, names), plan.len(), kind, changed)?;
        self.kernels_can_start(&plan, begin)
    }
}

#[path = "job_rollback.rs"]
mod rollback;
#[path = "job_steps.rs"]
mod steps;

#[cfg(test)]
#[path = "job_fake.rs"]
mod fake;

#[cfg(test)]
#[path = "job_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "job_rollback_tests.rs"]
mod rollback_tests;

#[cfg(test)]
#[path = "job_safety_tests.rs"]
mod safety_tests;
