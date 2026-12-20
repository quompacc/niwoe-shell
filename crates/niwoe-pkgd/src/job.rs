//! One operation from start to end: check for updates, update, install or
//! remove. Runs on a worker thread; the D-Bus side only sees the [`Sink`]
//! calls and the [`Outcome`].
//!
//! Order of a change: package database free → repository index → plan
//! (dry run) → snapshot → xbps itself first if it is outdated → the
//! transaction → unfinished packages configured → restart marker. Cancel
//! is honoured between steps and inside a run until xbps starts changing
//! the system.

use std::path::PathBuf;
use std::time::Duration;

use crate::parse::{self, Effect, ErrorKind, Planned};
use crate::runner::{self, Control, Flow, Program, Stop, Stream};
use crate::snapshot::Reason;
use crate::track::{Phase, Tracker};

const SYNC_LIMIT: Duration = Duration::from_secs(10 * 60);
const QUERY_LIMIT: Duration = Duration::from_secs(5 * 60);
/// Downloading a large update over a slow line; after the point of no
/// return there is no limit (see `runner`).
const TRANSACTION_LIMIT: Duration = Duration::from_secs(2 * 60 * 60);
/// Log lines one operation sends at most; the rest is counted.
const MAX_LOG_LINES: usize = 20_000;
/// Standard output kept for parsing (dry run, package list).
const MAX_CAPTURE: usize = 8 << 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Operation {
    Check,
    /// Empty: everything.
    Update(Vec<String>),
    Install(Vec<String>),
    Remove(Vec<String>),
}

impl Operation {
    pub fn id(&self) -> &'static str {
        match self {
            Operation::Check => "check",
            Operation::Update(_) => "update",
            Operation::Install(_) => "install",
            Operation::Remove(_) => "remove",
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
    fn free_bytes(&self) -> Option<u64>;
    /// Takes the snapshot, prunes old ones; returns its name and notes.
    fn take(&self, reason: Reason) -> Result<(String, Vec<String>), String>;
}

pub struct Tools {
    pub install: PathBuf,
    pub remove: PathBuf,
    pub query: PathBuf,
    pub reconfigure: PathBuf,
    /// xbps' package database lock.
    pub lock: PathBuf,
    pub marker_dir: PathBuf,
}

impl Tools {
    pub fn system() -> Self {
        Self {
            install: "/usr/bin/xbps-install".into(),
            remove: "/usr/bin/xbps-remove".into(),
            query: "/usr/bin/xbps-query".into(),
            reconfigure: "/usr/bin/xbps-reconfigure".into(),
            lock: "/var/db/xbps/lock".into(),
            marker_dir: crate::marker::DIR.into(),
        }
    }

    fn program(path: &std::path::Path, args: &[&str], names: &[String]) -> Program {
        let mut argv: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        if !names.is_empty() {
            argv.push("--".into());
            argv.extend(names.iter().cloned());
        }
        Program {
            path: path.to_path_buf(),
            args: argv,
        }
    }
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
}

impl Fail {
    fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

pub struct Job<'a> {
    pub tools: &'a Tools,
    pub snapshots: &'a dyn Snapshots,
    pub sink: &'a dyn Sink,
    pub control: &'a Control,
    logged: std::cell::Cell<usize>,
}

/// Outcome of one run of a program.
struct Ran {
    stdout: String,
    tracker: Tracker,
    finished: runner::Finished,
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
        }
    }

    pub fn run(&self, op: &Operation) -> Outcome {
        let result = match op {
            Operation::Check => self.check().map(|entries| Outcome {
                success: true,
                entries,
                ..Outcome::default()
            }),
            Operation::Update(names) => self.change(Kind::Update, names),
            Operation::Install(names) => self.change(Kind::Install, names),
            Operation::Remove(names) => self.change(Kind::Remove, names),
        };
        self.sink.phase(Phase::Idle, false);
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

    /// Another xbps holds the package database: say so instead of waiting.
    fn database_free(&self) -> Result<(), Fail> {
        if lock_held(&self.tools.lock) {
            return Err(Fail::new(
                "locked",
                "the package database is locked by another xbps",
            ));
        }
        Ok(())
    }

    /// Runs `program`; logs its lines and follows them with a tracker.
    fn exec(
        &self,
        program: &Program,
        limit: Duration,
        tracker: Tracker,
        capture: bool,
        control: &Control,
    ) -> Result<Ran, Fail> {
        let mut tracker = tracker;
        let mut stdout = String::new();
        let finished = runner::run(program, control, limit, |stream, line| {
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
                self.sink.phase(phase, !tracker.committed);
            }
            if let Some((fraction, item)) = &step.progress {
                self.sink.progress(*fraction, item);
            }
            if step.flow == Some(Flow::Committed) {
                // Tell the client at once that cancel is no longer possible.
                if step.phase.is_none() {
                    self.sink.phase(Phase::Unpacking, false);
                }
            }
            step.flow.unwrap_or(Flow::Continue)
        })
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
        if ran.tracker.lock_wait {
            return Err(Fail::new(
                "locked",
                "the package database is locked by another xbps",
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
            return Err(Fail::new(kind.code(), text.clone()));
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

    fn simple(&self, program: Program, limit: Duration, capture: bool) -> Result<String, Fail> {
        let ran = self.exec(
            &program,
            limit,
            Tracker::new(1, false),
            capture,
            self.control,
        )?;
        Self::verdict(&ran)?;
        Ok(ran.stdout)
    }

    fn sync(&self) -> Result<(), Fail> {
        self.sink.phase(Phase::Refreshing, true);
        self.simple(
            Tools::program(&self.tools.install, &["-S"], &[]),
            SYNC_LIMIT,
            false,
        )
        .map(|_| ())
    }

    fn installed(&self) -> Result<Vec<(String, String, String)>, Fail> {
        let out = self.simple(
            Tools::program(&self.tools.query, &["-l"], &[]),
            QUERY_LIMIT,
            true,
        )?;
        Ok(parse::parse_installed(&out))
    }

    fn dry(&self, kind: Kind, names: &[String]) -> Result<Vec<Planned>, Fail> {
        let out = self.simple(kind.dry_program(self.tools, names), QUERY_LIMIT, true)?;
        Ok(parse::parse_dry_run(&out)
            .into_iter()
            .filter(|p| p.action != "hold")
            .collect())
    }

    fn check(&self) -> Result<Vec<Entry>, Fail> {
        self.database_free()?;
        self.sync()?;
        self.cancel_point()?;
        self.sink.phase(Phase::Resolving, true);
        let installed = self.installed()?;
        let planned = match self.dry(Kind::Update, &[]) {
            Err(fail) if fail.code == "xbps-outdated" => {
                self.log("xbps selbst hat ein Update; es wird zuerst installiert.");
                self.dry(Kind::Update, &["xbps".to_string()])?
            }
            other => other?,
        };
        Ok(planned
            .into_iter()
            .map(|p| Entry {
                current: installed
                    .iter()
                    .find(|(_, name, _)| *name == p.name)
                    .map(|(_, _, version)| version.clone())
                    .unwrap_or_default(),
                effect: parse::effect_of(&p.name),
                name: p.name,
                new: p.version,
                action: p.action,
                download: p.download_size,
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
        let free = self.snapshots.free_bytes().unwrap_or(0);
        if free < crate::snapshot::MIN_FREE_BYTES {
            return Err(Fail::new("low-space", format!("{} MiB free", free >> 20)));
        }
        let (name, notes) = self
            .snapshots
            .take(reason)
            .map_err(|e| Fail::new("snapshot-failed", e))?;
        self.log(&format!("Snapshot angelegt: {name}"));
        for note in notes {
            self.log(&note);
        }
        Ok(name)
    }

    /// The transaction itself; on failure after the point of no return
    /// unfinished packages are still configured.
    fn transact(&self, program: Program, total: usize, kind: Kind) -> Result<Vec<String>, Fail> {
        self.database_free()?;
        self.sink.phase(
            if kind == Kind::Remove {
                Phase::Removing
            } else {
                Phase::Downloading
            },
            true,
        );
        let ran = self.exec(
            &program,
            TRANSACTION_LIMIT,
            Tracker::new(total, kind == Kind::Remove),
            false,
            self.control,
        )?;
        let changed = ran.tracker.done.clone();
        if let Err(fail) = Self::verdict(&ran) {
            if ran.finished.committed {
                let _ = self.configure_rest();
            }
            return Err(fail);
        }
        // The plan may have counted packages xbps then left alone (held).
        self.sink.progress(1.0, "");
        Ok(changed)
    }

    /// `xbps-reconfigure -a` when packages were left unpacked. Never
    /// stopped: it gets its own control, so cancel cannot reach it.
    fn configure_rest(&self) -> Result<(), Fail> {
        let open = parse::unconfigured(&self.installed()?);
        if open.is_empty() {
            return Ok(());
        }
        self.sink.phase(Phase::Reconfiguring, false);
        self.log(&format!("Nicht fertig eingerichtet: {}", open.join(", ")));
        let program = Tools::program(&self.tools.reconfigure, &["-a"], &[]);
        let ran = self.exec(
            &program,
            Duration::MAX,
            Tracker::new(open.len(), false),
            false,
            &Control::default(),
        )?;
        let still = parse::unconfigured(&self.installed()?);
        if still.is_empty() && ran.finished.success() {
            return Ok(());
        }
        Err(Fail::new(
            "configure-failed",
            if still.is_empty() {
                ran.tracker.last_err_line.clone().unwrap_or_default()
            } else {
                still.join(", ")
            },
        ))
    }

    fn change(&self, kind: Kind, names: &[String]) -> Result<Outcome, Fail> {
        self.database_free()?;
        if kind != Kind::Remove {
            self.sync()?;
            self.cancel_point()?;
        }
        self.sink.phase(Phase::Resolving, true);
        let (mut plan, self_update) = match self.dry(kind, names) {
            Ok(plan) => (plan, false),
            Err(fail) if fail.code == "xbps-outdated" && kind != Kind::Remove => (Vec::new(), true),
            Err(fail) => return Err(fail),
        };
        if plan.is_empty() && !self_update {
            return Ok(Outcome {
                success: true,
                code: "up-to-date".into(),
                ..Outcome::default()
            });
        }
        self.cancel_point()?;
        let snapshot = self.snapshot(kind.reason())?;
        self.cancel_point()?;
        let mut changed = Vec::new();
        if self_update {
            self.sink.phase(Phase::SelfUpdate, true);
            self.log("Zuerst wird xbps selbst aktualisiert.");
            let xbps = ["xbps".to_string()];
            changed.extend(self.transact(
                Tools::program(&self.tools.install, &["-y", "-u"], &xbps),
                1,
                Kind::Update,
            )?);
            self.cancel_point()?;
            self.sink.phase(Phase::Resolving, true);
            plan = self.dry(kind, names)?;
        }
        let result = if plan.is_empty() {
            Ok(Vec::new())
        } else {
            self.transact(kind.program(self.tools, names), plan.len(), kind)
        };
        let effect = changed
            .iter()
            .chain(result.as_ref().map(|c| c.iter()).unwrap_or_default())
            .map(|n| parse::effect_of(n))
            .max()
            .unwrap_or_default();
        let mut all = changed;
        if let Ok(more) = &result {
            all.extend(more.iter().cloned());
        }
        if kind != Kind::Remove {
            if let Some(reason) = parse::restart_reason(&all) {
                if let Err(e) = crate::marker::write(&self.tools.marker_dir, reason) {
                    self.log(&format!("Neustart-Hinweis nicht geschrieben: {e}"));
                }
            }
        }
        let mut fail = result.err();
        if fail.is_none() {
            fail = self.configure_rest().err();
        }
        Ok(Outcome {
            success: fail.is_none(),
            code: fail
                .as_ref()
                .map(|f| f.code.to_string())
                .unwrap_or_default(),
            detail: fail.map(|f| f.detail).unwrap_or_default(),
            snapshot,
            effect,
            changed: all,
            entries: Vec::new(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Update,
    Install,
    Remove,
}

impl Kind {
    fn reason(self) -> Reason {
        match self {
            Kind::Update => Reason::Update,
            Kind::Install => Reason::Install,
            Kind::Remove => Reason::Remove,
        }
    }

    fn dry_program(self, tools: &Tools, names: &[String]) -> Program {
        match self {
            Kind::Update => Tools::program(&tools.install, &["-n", "-u"], names),
            Kind::Install => Tools::program(&tools.install, &["-n"], names),
            Kind::Remove => Tools::program(&tools.remove, &["-n", "-R"], names),
        }
    }

    fn program(self, tools: &Tools, names: &[String]) -> Program {
        match self {
            Kind::Update => Tools::program(&tools.install, &["-y", "-u"], names),
            Kind::Install => Tools::program(&tools.install, &["-y"], names),
            Kind::Remove => Tools::program(&tools.remove, &["-y", "-R"], names),
        }
    }
}

/// True while another process holds xbps' lock. Opens the file read-only
/// and never creates it.
pub fn lock_held(path: &std::path::Path) -> bool {
    use std::os::fd::AsRawFd;
    let Ok(file) = std::fs::File::open(path) else {
        return false;
    };
    // SAFETY: flock on our own descriptor; released right away.
    let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if rc == 0 {
        unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_UN) };
        return false;
    }
    std::io::Error::last_os_error().raw_os_error() == Some(libc::EWOULDBLOCK)
}

#[cfg(test)]
#[path = "job_tests.rs"]
mod tests;
