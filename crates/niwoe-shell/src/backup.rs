//! The page "Datensicherung" and the backups behind it: what the page
//! shows, what its buttons do, and when a backup starts on its own. The
//! work itself is in `niwoe-backup`; it runs on workers (`worker`).

pub(crate) mod action;
pub(crate) mod folder;
pub(crate) mod text;
mod worker;

pub(crate) use action::Action;

use niwoe_backup::found::Found;
use niwoe_backup::places::Place;
use niwoe_backup::restic::Progress;
use niwoe_backup::{Failure, Record, Settings, Snapshot};
use niwoe_i18n::t;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::Mutex;

/// The part of the page that is open.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) enum Step {
    #[default]
    Home,
    /// Where to; `existing`: a backup that is there already is wanted.
    Places { existing: bool },
    /// What is in the place already, and a new one beside it: which?
    Which {
        found: Vec<Found>,
        new: Option<PathBuf>,
    },
    /// The new key, to be kept before the first backup.
    Key { target: PathBuf, key: String },
    /// The key of a backup that is there is typed.
    Unlock {
        target: PathBuf,
        typed: String,
        failed: Option<Failure>,
    },
    /// The folders left out.
    Folders,
    /// The backups files can come back from.
    Restore,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Checking,
    BackingUp,
    CleaningUp,
    Testing,
    Restoring,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Work {
    pub(crate) kind: Kind,
    pub(crate) progress: Progress,
    pub(crate) stopping: bool,
}

/// What the last click led to, shown until the next one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Note {
    Failed(Failure),
    NoBackupThere,
    NotOpened,
    Restored(PathBuf),
    KeyCopied,
    KeyPrinted,
    NotPrinted,
    NothingToPaste,
    NotSaved,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct View {
    /// Read from disk; before that the page says nothing.
    pub(crate) loaded: bool,
    pub(crate) settings: Option<Settings>,
    pub(crate) record: Record,
    pub(crate) step: Step,
    pub(crate) places: Option<Vec<Place>>,
    pub(crate) snapshots: Option<Result<Vec<Snapshot>, Failure>>,
    pub(crate) work: Option<Work>,
    pub(crate) note: Option<Note>,
    /// The key while it is shown.
    pub(crate) key: Option<String>,
    /// Other drives in the home folder: not in the backup.
    pub(crate) elsewhere: Vec<PathBuf>,
    /// The backups are open as folders.
    pub(crate) showing: bool,
}

/// What the shell does after an action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Follow {
    Nothing,
    /// A folder is chosen in a dialog, in front of everything.
    Pick(folder::Purpose),
    /// The file manager at the network, to open a share.
    Network,
    Open(PathBuf),
}

static STATE: Mutex<Option<View>> = Mutex::new(None);
static CHANGED: AtomicBool = AtomicBool::new(false);
static REOPEN: AtomicBool = AtomicBool::new(false);
static OPEN: Mutex<Option<PathBuf>> = Mutex::new(None);
/// The clock second the shell started, for the pause after the login.
static STARTED: AtomicI64 = AtomicI64::new(0);
const AFTER_LOGIN: i64 = 120;

/// Changes the view; the first change since the last look wakes the loop.
fn update(f: impl FnOnce(&mut View)) {
    if let Ok(mut state) = STATE.lock() {
        f(state.get_or_insert_default());
    }
    if !CHANGED.swap(true, Ordering::AcqRel) {
        crate::wake::wake();
    }
}

pub(crate) fn view() -> View {
    STATE
        .lock()
        .ok()
        .and_then(|state| state.clone())
        .unwrap_or_default()
}

pub(crate) fn take_changed() -> bool {
    CHANGED.swap(false, Ordering::AcqRel)
}

/// Whether a dialog is done and the page comes back.
pub(crate) fn take_reopen() -> bool {
    REOPEN.swap(false, Ordering::AcqRel)
}

/// A folder to show in the file manager.
pub(crate) fn take_open() -> Option<PathBuf> {
    OPEN.lock().ok()?.take()
}

pub(crate) fn available() -> bool {
    use std::sync::OnceLock;
    static THERE: OnceLock<bool> = OnceLock::new();
    *THERE.get_or_init(|| crate::settings_view::program_on_path("restic"))
}

fn now() -> i64 {
    niwoe_sys::local_time::unix_now()
}

fn home() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    // A linked home folder would be backed up as nothing but the link.
    let home = std::fs::canonicalize(home).ok()?;
    (home.is_absolute() && home != std::path::Path::new("/")).then_some(home)
}

fn settings_file() -> PathBuf {
    niwoe_config::config_directory().join("backup.toml")
}

fn key_file() -> PathBuf {
    niwoe_config::config_directory().join("backup-key")
}

fn record_file() -> Option<PathBuf> {
    let state = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| Some(home()?.join(".local/state")))?;
    Some(state.join("niwoe/backup.toml"))
}

/// Reads the files once.
fn load() {
    if view().loaded {
        return;
    }
    let settings = niwoe_backup::settings::load(&settings_file());
    let record = record_file()
        .and_then(|file| niwoe_backup::settings::load(&file).ok().flatten())
        .unwrap_or_default();
    update(|v| {
        v.loaded = true;
        v.record = record;
        match settings {
            Ok(settings) => v.settings = settings,
            Err(error) => {
                tracing::warn!("backup settings: {error}");
                v.note = Some(Note::Failed(Failure::Other));
            }
        }
    });
}

fn save_record() {
    write_record(&view().record);
}

fn write_record(record: &Record) {
    if let Some(file) = record_file() {
        if let Err(error) = niwoe_backup::settings::save(&file, record) {
            tracing::warn!("backup record: {error}");
        }
    }
}

/// Which drives in the home folder are not in the backup.
fn look_elsewhere() {
    let (v, home) = (view(), home());
    if let (Some(settings), Some(home)) = (v.settings, home) {
        let found = niwoe_backup::parts::elsewhere(&home, &settings.exclude);
        if found != v.elsewhere {
            update(|v| v.elsewhere = found);
        }
    }
}

/// The page opens.
pub(crate) fn open() {
    load();
    look_elsewhere();
    update(|v| {
        v.key = None;
        // A result stays until the page is left, a hint does not.
        if !matches!(v.note, Some(Note::Restored(_) | Note::Failed(_))) {
            v.note = None;
        }
    });
    let v = view();
    if matches!(v.step, Step::Places { .. }) {
        worker::list_places();
    }
    if v.settings.is_some() {
        worker::list_snapshots();
    }
}

/// Once a minute: starts what is due. Gives a notice when there has been
/// no backup for days, once a day.
pub(crate) fn tick() -> Option<(String, String)> {
    let now = now();
    let started = STARTED.load(Ordering::Relaxed);
    if started == 0 {
        STARTED.store(now, Ordering::Relaxed);
        load();
        worker::watch_drives();
        // Nobody would notice: without settings there is no backup to miss.
        return matches!(view().note, Some(Note::Failed(_))).then(|| {
            let text =
                t!("Its settings cannot be read. Nothing is backed up until it is set up again.");
            (t!("Data backup").into(), text.into())
        });
    }
    if (0..AFTER_LOGIN).contains(&(now - started)) {
        return None;
    }
    let v = view();
    let settings = v.settings.as_ref()?;
    if v.work.is_some() {
        return None;
    }
    let mut record = v.record.clone();
    if record.failure == Failure::Missing.code()
        && niwoe_backup::places::came_back(&settings.target, record.last_try)
    {
        // The pause after a failure is over: its drive is there again.
        record.last_try = 0;
    }
    let starts = niwoe_backup::schedule::due(settings, &record, now);
    if starts {
        worker::back_up();
    }
    let day = niwoe_backup::schedule::day;
    if v.record.damaged && day(v.record.told) != day(now) {
        update(|v| v.record.told = now);
        save_record();
        return Some((t!("The backup is damaged").into(), text::damaged().into()));
    }
    // The one that starts now may still fix it.
    if starts || v.record.failure.is_empty() || v.record.failure == "cancelled" {
        return None;
    }
    let days = niwoe_backup::schedule::overdue(settings, &v.record, now)?;
    if day(v.record.told) == day(now) {
        return None;
    }
    update(|v| v.record.told = now);
    save_record();
    let failure = Failure::from_code(&v.record.failure).unwrap_or(Failure::Other);
    let place = niwoe_backup::places::target_name(&settings.target);
    Some((text::days_without(days), text::failure(failure, &place)))
}
