//! The Settings page "Updates": what the package service `niwoe-pkgd`
//! reports, and the requests the page sends it.
//!
//! The shell stays unprivileged and talks to the service only over the
//! system bus (`updates/client.rs`, on worker threads). Workers change the
//! shared [`View`] and wake the event loop once per burst of changes; the
//! page reads a copy when it is built. Without the service (not installed)
//! the page falls back to the old read-only list from `xbps-install -Mun`.

#[path = "updates/background.rs"]
mod background;
#[path = "updates/client.rs"]
mod client;
#[path = "updates/restore.rs"]
pub(crate) mod restore;
#[path = "updates/text.rs"]
pub(crate) mod text;

use std::collections::VecDeque;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

/// Log lines kept for the page; the service sends more, the oldest go.
const LOG_KEEP: usize = 200;
/// Fetching the repository index over a slow mirror can take a while.
const XBPS_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(120);

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) enum Service {
    #[default]
    Unknown,
    Available,
    /// Not installed: read-only list, no installing.
    Missing,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) enum CheckState {
    #[default]
    Idle,
    Checking,
    Ready,
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Entry {
    pub(crate) name: String,
    pub(crate) current: String,
    pub(crate) new: String,
    pub(crate) download: u64,
    /// "", "restart" or "relogin".
    pub(crate) effect: String,
}

/// What a run of the service does: the system update of the page
/// "Aktualisierungen", or the store installing or removing one program.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) enum Job {
    #[default]
    Update,
    Install(String),
    Remove(String),
    /// The page "Wiederherstellung": back to the snapshot of this name.
    Rollback(String),
    /// Programs from Flathub (`crate::flathub`), without the service.
    Flathub(crate::flathub::Task),
}

impl Job {
    /// The package a store job is about.
    pub(crate) fn package(&self) -> Option<&str> {
        use crate::flathub::Task;
        match self {
            Job::Install(name) | Job::Remove(name) => Some(name),
            Job::Flathub(Task::Install(id) | Task::Remove(id)) => Some(id),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Running {
    pub(crate) job: Job,
    /// The service's phase id, or "authorizing" while polkit asks.
    pub(crate) phase: String,
    pub(crate) cancellable: bool,
    pub(crate) fraction: f64,
    pub(crate) item: String,
    pub(crate) cancel_requested: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Finished {
    pub(crate) job: Job,
    pub(crate) success: bool,
    pub(crate) code: String,
    pub(crate) detail: String,
    pub(crate) snapshot: String,
    pub(crate) effect: String,
    pub(crate) changed: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct View {
    pub(crate) service: Service,
    /// Whether a snapshot is taken, and the file system of `/`.
    pub(crate) snapshots: Option<(bool, String)>,
    pub(crate) check: CheckState,
    pub(crate) entries: Vec<Entry>,
    /// Updates from Flathub, when the user turned it on.
    pub(crate) flathub: Vec<Entry>,
    /// Local time of the last successful check, "14:02".
    pub(crate) checked_at: Option<String>,
    pub(crate) running: Option<Running>,
    pub(crate) finished: Option<Finished>,
    pub(crate) log: VecDeque<String>,
    pub(crate) log_open: bool,
    pub(crate) restore: restore::Restore,
}

impl View {
    pub(crate) fn push_log(&mut self, line: String) {
        if self.log.len() == LOG_KEEP {
            self.log.pop_front();
        }
        self.log.push_back(line);
    }

    /// The end of a run: the list of updates loses what was installed.
    /// A finished run takes the job of the running one, so the result
    /// shows where the run was started.
    pub(crate) fn apply_finished(&mut self, mut finished: Finished) {
        if let Some(running) = self.running.take() {
            finished.job = running.job;
        }
        if finished.job == Job::Update && finished.success && finished.code == "up-to-date" {
            self.entries.clear();
        } else {
            self.entries.retain(|e| !finished.changed.contains(&e.name));
            self.flathub.retain(|e| !finished.changed.contains(&e.name));
        }
        self.finished = Some(finished);
    }

    pub(crate) fn can_install(&self) -> bool {
        self.running.is_none()
            && self.check == CheckState::Ready
            && ((self.service == Service::Available && !self.entries.is_empty())
                || !self.flathub.is_empty())
    }

    /// Updates of Void and of Flathub.
    pub(crate) fn count(&self) -> usize {
        self.entries.len() + self.flathub.len()
    }

    /// Whether "Alle aktualisieren" is shown greyed out: only while a new
    /// check runs over a list that still has updates, so the button does
    /// not jump away and back. With nothing to install it is hidden
    /// (DESIGN.md: what is not available is not shown).
    pub(crate) fn install_waits(&self) -> bool {
        self.service == Service::Available
            && self.running.is_none()
            && self.check == CheckState::Checking
            && self.count() > 0
    }
}

static STATE: OnceLock<Mutex<View>> = OnceLock::new();
static STARTED: AtomicBool = AtomicBool::new(false);
static CHANGED: AtomicBool = AtomicBool::new(false);
static ENDED: AtomicBool = AtomicBool::new(false);

fn state() -> &'static Mutex<View> {
    STATE.get_or_init(|| Mutex::new(View::default()))
}

/// Changes the view from a worker. Wakes the event loop only for the first
/// change since the page last looked, so a burst of log lines costs one
/// redraw.
pub(crate) fn update(f: impl FnOnce(&mut View)) {
    if let Ok(mut view) = state().lock() {
        f(&mut view);
    }
    if !CHANGED.swap(true, Ordering::AcqRel) {
        crate::wake::wake();
    }
}

/// The page opens: the first time, or after a failure, ask the service.
pub(crate) fn open() {
    let failed = state()
        .lock()
        .is_ok_and(|v| v.running.is_none() && matches!(v.check, CheckState::Failed(_)));
    if !STARTED.swap(true, Ordering::SeqCst) || failed {
        ask();
    }
}

fn ask() {
    background::asked();
    client::spawn(client::Task::Check);
    crate::flathub::check();
}

/// Once a minute, with a network: looks for updates when it is time, so
/// the bar can show them. A result on the page stays.
pub(crate) fn look() {
    if state().lock().is_ok_and(|v| background::due(&v)) {
        STARTED.store(true, Ordering::SeqCst);
        ask();
    }
}

/// A copy for the page (taken when it opens and after each change).
pub(crate) fn view() -> View {
    state().lock().map(|v| v.clone()).unwrap_or_default()
}

/// Whether the view changed since the last call (the event loop redraws).
pub(crate) fn take_changed() -> bool {
    CHANGED.swap(false, Ordering::AcqRel)
}

/// Whether an update ended since the last call (the restart mark is read).
pub(crate) fn take_ended() -> bool {
    ENDED.swap(false, Ordering::AcqRel)
}

pub(super) fn mark_ended() {
    ENDED.store(true, Ordering::Release);
}

pub(crate) fn check_now() {
    let idle = state()
        .lock()
        .map(|v| v.running.is_none() && v.check != CheckState::Checking)
        .unwrap_or(false);
    if idle {
        STARTED.store(true, Ordering::SeqCst);
        // A new check takes the last run's result off the page.
        update(|v| v.finished = None);
        ask();
    }
}

pub(crate) fn install_all() {
    let (ready, void) = state()
        .lock()
        .map(|v| {
            let void = v.service == Service::Available && !v.entries.is_empty();
            (v.can_install(), void)
        })
        .unwrap_or_default();
    if ready && void {
        start(Job::Update);
    } else if ready {
        crate::flathub::start(crate::flathub::Task::Update { after: Vec::new() });
    }
}

/// The store installs one program, or removes it. Refused while another
/// run of the shell is going on; the service itself also answers `busy`.
pub(crate) fn install_package(name: &str) -> bool {
    run_package(Job::Install(name.to_string()))
}

pub(crate) fn remove_package(name: &str) -> bool {
    run_package(Job::Remove(name.to_string()))
}

fn run_package(job: Job) -> bool {
    let valid = job
        .package()
        .is_some_and(niwoe_catalog::xbps::valid_package_name);
    // The service runs one thing at a time, a check too.
    let idle = state()
        .lock()
        .map(|v| {
            v.running.is_none() && v.check != CheckState::Checking && v.service != Service::Missing
        })
        .unwrap_or(false);
    if valid && idle {
        start(job);
    }
    valid && idle
}

/// Starts a run of flatpak unless something runs.
pub(crate) fn run_flathub(task: crate::flathub::Task) -> bool {
    let idle = state().lock().is_ok_and(|v| v.running.is_none());
    if idle {
        crate::flathub::start(task);
    }
    idle
}

/// The end of a run of flatpak.
pub(crate) fn end_flathub(finished: Finished) {
    update(|v| v.apply_finished(finished));
    mark_ended();
}

fn start(job: Job) {
    update(|v| {
        v.finished = None;
        v.log.clear();
        v.running = Some(Running {
            job: job.clone(),
            phase: "authorizing".into(),
            ..Running::default()
        });
    });
    client::spawn(client::Task::Run(job));
}

pub(crate) fn cancel() {
    let cancellable = state()
        .lock()
        .map(|v| v.running.as_ref().is_some_and(|r| r.cancellable))
        .unwrap_or(false);
    if cancellable {
        update(|v| {
            if let Some(r) = v.running.as_mut() {
                r.cancel_requested = true;
            }
        });
        let flathub = state()
            .lock()
            .is_ok_and(|v| matches!(v.running.as_ref().map(|r| &r.job), Some(Job::Flathub(_))));
        if flathub {
            crate::flathub::cancel();
        } else {
            client::spawn(client::Task::Cancel);
        }
    }
}

pub(crate) fn toggle_log() {
    update(|v| v.log_open = !v.log_open);
}

/// The local time now.
fn local_clock() -> Option<String> {
    // SAFETY: localtime_r writes into a zeroed tm we own.
    unsafe {
        let now = niwoe_sys::local_time::unix_now();
        let mut tm = std::mem::zeroed::<libc::tm>();
        if libc::localtime_r(&now, &mut tm).is_null() {
            return None;
        }
        Some(niwoe_sys::local_time::clock(
            tm.tm_hour as u32,
            tm.tm_min as u32,
        ))
    }
}

/// Without the service: `xbps-install -Mun` keeps the fetched index in
/// memory, so no root is needed, and `-n` only reports.
fn legacy_query() -> Result<Vec<Entry>, String> {
    let mut command = Command::new("xbps-install");
    command.env("LC_ALL", "C").arg("-Mun");
    match crate::process::output_with_timeout(&mut command, XBPS_TIMEOUT) {
        Some(out) if out.status.success() => {
            Ok(parse_updates(&String::from_utf8_lossy(&out.stdout)))
        }
        Some(out) => {
            tracing::warn!(
                "xbps-install -Mun exited {:?}: {}",
                out.status,
                String::from_utf8_lossy(&out.stderr).trim()
            );
            Err("network".into())
        }
        None => {
            tracing::warn!("xbps-install -Mun did not run or timed out");
            Err("network".into())
        }
    }
}

/// Updates from `xbps-install -n` output:
/// `pkgver action arch repository installed_size download_size`.
fn parse_updates(stdout: &str) -> Vec<Entry> {
    stdout
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let pkgver = fields.next()?;
            (fields.next()? == "update").then_some(())?;
            let download = fields.nth(3).and_then(|s| s.parse().ok()).unwrap_or(0);
            let (name, new) = pkgver.rsplit_once('-')?;
            (!name.is_empty()).then(|| Entry {
                name: name.to_string(),
                current: String::new(),
                new: new.to_string(),
                download,
                effect: String::new(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_extracts_updates_only() {
        let out = "\
kitty-0.48.0_1 update x86_64 https://repo-default.voidlinux.org/current 1180160 512000
libfoo2-2.0_1 install x86_64 https://repo-default.voidlinux.org/current 20480 8192
xdg-desktop-portal-gtk-1.15.2_1 update x86_64 https://repo-default.voidlinux.org/current 300000 90000
";
        let entries = parse_updates(out);
        let names: Vec<_> = entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["kitty", "xdg-desktop-portal-gtk"]);
        assert_eq!(entries[0].new, "0.48.0_1");
        assert_eq!(entries[0].download, 512_000);
    }

    #[test]
    fn parse_ignores_blanks_and_noise() {
        assert!(parse_updates("\n  \nfoo\n").is_empty());
    }

    fn entry(name: &str) -> Entry {
        Entry {
            name: name.into(),
            current: "1_1".into(),
            new: "2_1".into(),
            download: 0,
            effect: String::new(),
        }
    }

    #[test]
    fn finishing_removes_what_was_installed() {
        let mut view = View {
            service: Service::Available,
            check: CheckState::Ready,
            entries: vec![entry("cairo"), entry("glib")],
            running: Some(Running::default()),
            ..View::default()
        };
        assert!(!view.can_install(), "not while something runs");
        view.apply_finished(Finished {
            success: true,
            changed: vec!["cairo".into()],
            ..Finished::default()
        });
        assert_eq!(view.entries, vec![entry("glib")]);
        assert!(view.running.is_none());
        assert!(view.can_install());
        view.apply_finished(Finished {
            success: true,
            code: "up-to-date".into(),
            ..Finished::default()
        });
        assert!(view.entries.is_empty());
        assert!(!view.can_install());
        assert!(!view.install_waits(), "up to date: the button is hidden");
    }

    #[test]
    fn install_button_waits_only_while_rechecking_a_list() {
        let mut view = View {
            service: Service::Available,
            check: CheckState::Checking,
            entries: vec![entry("cairo")],
            ..View::default()
        };
        assert!(view.install_waits());
        view.entries.clear();
        assert!(!view.install_waits(), "nothing known to install");
        view.entries.push(entry("cairo"));
        view.service = Service::Missing;
        assert!(!view.install_waits(), "no service: display only");
    }

    #[test]
    fn the_log_keeps_the_newest_lines() {
        let mut view = View::default();
        for i in 0..LOG_KEEP + 5 {
            view.push_log(i.to_string());
        }
        assert_eq!(view.log.len(), LOG_KEEP);
        assert_eq!(view.log.front().map(String::as_str), Some("5"));
    }

    #[test]
    fn a_store_job_keeps_the_update_list_and_its_result_stays_in_the_store() {
        let mut view = View {
            service: Service::Available,
            check: CheckState::Ready,
            entries: vec![entry("cairo")],
            running: Some(Running {
                job: Job::Install("gnome-mines".into()),
                ..Running::default()
            }),
            ..View::default()
        };
        view.apply_finished(Finished {
            success: true,
            code: "up-to-date".into(),
            changed: vec!["gnome-mines".into()],
            ..Finished::default()
        });
        assert_eq!(view.entries, vec![entry("cairo")], "not an update");
        assert_eq!(
            view.finished.as_ref().map(|f| &f.job),
            Some(&Job::Install("gnome-mines".into()))
        );
        assert_eq!(Job::Remove("x".into()).package(), Some("x"));
        assert_eq!(Job::Update.package(), None);
    }

    #[test]
    fn installing_needs_the_service() {
        let view = View {
            service: Service::Missing,
            check: CheckState::Ready,
            entries: vec![entry("cairo")],
            ..View::default()
        };
        assert!(!view.can_install());
    }
}
