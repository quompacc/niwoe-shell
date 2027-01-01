//! The threads behind the page. One job at a time holds the backup; lists
//! are read beside it.

use super::{key_file, now, save_record, update, view, Kind, Note, Settings, Step, Work, OPEN};
use niwoe_backup::places::Place;
use niwoe_backup::restic::{Progress, Running};
use niwoe_backup::{found, places, Failure, Repo, Snapshot};
use std::io::Write;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::time::Duration;

static JOB: AtomicBool = AtomicBool::new(false);
static RUNNING: Running = Running::new();
static LISTING: AtomicBool = AtomicBool::new(false);
static LIST_RUN: Running = Running::new();
/// The backups shown as folders.
static SHOWING: AtomicBool = AtomicBool::new(false);
static SHOW_RUN: Running = Running::new();

/// Longer than any drive needs to say which backups it has.
const PATIENCE: Duration = Duration::from_secs(90);

/// Lets others go on when this goes, also after a panic.
struct Release(&'static AtomicBool);

impl Drop for Release {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

fn thread(name: &str, body: impl FnOnce() + Send + 'static) -> bool {
    std::thread::Builder::new()
        .name(name.into())
        .spawn(body)
        .is_ok()
}

/// Runs `body` as the one job; nothing happens while another runs.
fn job(kind: Kind, body: impl FnOnce() + Send + 'static) {
    if JOB.swap(true, Ordering::AcqRel) {
        return;
    }
    RUNNING.reset();
    begin(kind);
    /// The work is no longer shown, then the next may begin.
    struct Done(#[allow(dead_code)] Release);
    impl Drop for Done {
        fn drop(&mut self) {
            update(|v| v.work = None);
        }
    }
    // Dropped as well when the thread does not start.
    let done = Done(Release(&JOB));
    thread("backup", move || {
        let _done = done;
        body();
    });
}

fn begin(kind: Kind) {
    update(|v| {
        let stopping = v.work.as_ref().is_some_and(|w| w.stopping);
        v.work = Some(Work {
            kind,
            progress: Progress::default(),
            stopping,
        });
    });
}

fn show_progress(progress: Progress) {
    update(|v| {
        if let Some(work) = v.work.as_mut() {
            work.progress = progress;
        }
    });
}

pub(super) fn stop() {
    update(|v| {
        if let Some(work) = v.work.as_mut() {
            work.stopping = true;
        }
    });
    RUNNING.cancel();
}

fn repo(target: PathBuf, running: &Running) -> Repo<'_> {
    Repo::new(target, key_file(), running)
}

pub(super) fn list_places() {
    thread("backup-places", || {
        let list = places::list();
        update(|v| v.places = Some(list));
    });
}

pub(super) fn list_snapshots() {
    if LISTING.swap(true, Ordering::AcqRel) {
        return;
    }
    let release = Release(&LISTING);
    LIST_RUN.reset();
    let (end, ended) = std::sync::mpsc::channel::<()>();
    thread("backup-list", move || {
        let _release = release;
        // Tells the other thread when it is dropped.
        let _end = end;
        if let Some(settings) = view().settings {
            places::reopen(&settings.target);
            let list = repo(settings.target, &LIST_RUN).snapshots();
            let list = list.map_err(|failure| match failure {
                // Nobody else stops it: it took too long.
                Failure::Cancelled => Failure::Missing,
                failure => failure,
            });
            update(|v| v.snapshots = Some(list));
        }
    });
    // A share whose server is gone never answers.
    thread("backup-wait", move || {
        if ended.recv_timeout(PATIENCE) == Err(RecvTimeoutError::Timeout) {
            LIST_RUN.cancel();
            update(|v| v.snapshots = Some(Err(Failure::Missing)));
        }
    });
}

/// A place was picked. Where there is a choice, or a backup that would no
/// longer go on, the page asks before anything happens.
pub(super) fn choose(place: Place, existing: bool) {
    job(Kind::Checking, move || {
        let Some(place) = places::open(&place) else {
            return update(|v| v.note = Some(Note::NotOpened));
        };
        let user = std::env::var("USER").unwrap_or_else(|_| "user".into());
        let host = std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
        let found = found::list(&place);
        let new = (!existing && !places::is_repository(&place))
            .then(|| found::free_target(&place, &user.replace('/', "_"), host.trim()));
        match (found.as_slice(), new) {
            ([], None) => update(|v| v.note = Some(Note::NoBackupThere)),
            ([one], None) if view().settings.is_none() => use_existing(one.path.clone()),
            ([], Some(new)) if view().settings.is_none() => use_new(new),
            (_, new) => update(|v| v.step = Step::Which { found, new }),
        }
    });
}

pub(super) fn take(target: PathBuf) {
    job(Kind::Checking, move || use_existing(target));
}

pub(super) fn make(target: PathBuf) {
    job(Kind::Checking, move || use_new(target));
}

/// Goes on with a backup that is there; it asks for its key, unless the key
/// of this account fits.
fn use_existing(target: PathBuf) {
    if repo(target.clone(), &RUNNING).check_key().is_ok() {
        return adopt(target);
    }
    update(|v| {
        v.step = Step::Unlock {
            target,
            typed: String::new(),
            failed: None,
        };
    });
}

/// A new backup gets its key; another place for one that is set up keeps
/// the key it has.
fn use_new(target: PathBuf) {
    if view().settings.is_some() && key_file().exists() {
        match repo(target.clone(), &RUNNING).create() {
            Ok(()) => adopt(target),
            Err(failure) => update(|v| v.note = Some(Note::Failed(failure))),
        }
        return;
    }
    match niwoe_backup::key::generate() {
        Ok(key) => update(|v| v.step = Step::Key { target, key }),
        Err(error) => {
            tracing::warn!("backup key: {error}");
            update(|v| v.note = Some(Note::Failed(Failure::Other)));
        }
    }
}

/// The new key is kept: make the backup and begin with it.
pub(super) fn set_up(target: PathBuf, key: String) {
    job(Kind::Checking, move || {
        let made = Repo::with_key(target.clone(), key.clone(), &RUNNING).create();
        match made {
            Ok(()) => keep_key(&key, target),
            Err(failure) => update(|v| v.note = Some(Note::Failed(failure))),
        }
    });
}

/// The key of a backup that is there was typed.
pub(super) fn take_over(target: PathBuf, key: String) {
    job(Kind::Checking, move || {
        let checked = Repo::with_key(target.clone(), key.clone(), &RUNNING).check_key();
        match checked {
            Ok(()) => keep_key(&key, target),
            Err(failure) => update(|v| {
                if let Step::Unlock { failed, .. } = &mut v.step {
                    *failed = Some(failure);
                }
            }),
        }
    });
}

/// Writes the key, then the settings. The key of an earlier backup stays
/// beside it: without it that backup would be lost.
fn keep_key(key: &str, target: PathBuf) {
    let file = key_file();
    let old = niwoe_backup::key::read(&file).ok().filter(|old| old != key);
    let aside = old.map_or(Ok(()), |_| {
        std::fs::rename(&file, file.with_file_name(format!("backup-key-{}", now())))
    });
    let kept = aside.and_then(|()| niwoe_backup::key::write(&file, key));
    match kept {
        Ok(()) => adopt(target),
        Err(error) => {
            tracing::warn!("backup key: {error}");
            update(|v| v.note = Some(Note::NotSaved));
        }
    }
}

/// `target` is the backup from now on, with the choices made before; the
/// first run follows.
fn adopt(target: PathBuf) {
    let settings = match view().settings {
        Some(old) => Settings {
            on: true,
            target,
            ..old
        },
        None => Settings::new(target),
    };
    if let Err(error) = niwoe_backup::settings::save(&super::settings_file(), &settings) {
        tracing::warn!("backup settings: {error}");
        return update(|v| v.note = Some(Note::NotSaved));
    }
    stop_browsing();
    update(|v| {
        v.settings = Some(settings);
        v.step = Step::Home;
        v.snapshots = None;
        v.record = niwoe_backup::Record {
            since: now(),
            ..Default::default()
        };
    });
    save_record();
    watch_drives();
    run_backup();
}

pub(super) fn back_up() {
    if view().settings.is_some() {
        job(Kind::BackingUp, run_backup);
    }
}

fn run_backup() {
    let (Some(settings), Some(home)) = (view().settings, super::home()) else {
        return;
    };
    begin(Kind::BackingUp);
    super::look_elsewhere();
    // Stays when the session ends in the middle.
    super::write_record(&niwoe_backup::Record {
        last_try: now(),
        failure: Failure::CutOff.code().into(),
        ..view().record
    });
    places::reopen(&settings.target);
    let repo = repo(settings.target.clone(), &RUNNING);
    let result = repo
        .unlock()
        .and_then(|()| repo.backup(&home, &settings.exclude, show_progress));
    let day = niwoe_backup::schedule::day;
    let at = now();
    // Freeing space reads a lot: once a day, and not under open folders.
    let clean = result.is_ok()
        && day(view().record.last_cleanup) != day(at)
        && !SHOWING.load(Ordering::Acquire);
    update(|v| {
        v.record.last_try = at;
        match result {
            Ok(unread) => {
                v.record.last_success = at;
                v.record.failure.clear();
                v.record.unread = unread;
            }
            Err(failure) => {
                v.record.failure = failure.code().into();
                if failure == Failure::Missing {
                    v.snapshots = Some(Err(failure));
                }
            }
        }
    });
    save_record();
    match result {
        Ok(unread) => tracing::info!(unread, "backup done"),
        Err(failure) => tracing::warn!("backup failed: {}", failure.code()),
    }
    if clean {
        begin(Kind::CleaningUp);
        match repo.clean_up(&home, settings.keep, settings.every) {
            Ok(()) => {
                update(|v| v.record.last_cleanup = at);
                save_record();
            }
            // The backup itself is good; the next one tries again.
            Err(failure) => tracing::warn!("backup clean-up: {}", failure.code()),
        }
    }
    if result.is_ok()
        && niwoe_backup::schedule::test_due(&view().record, at)
        && !SHOWING.load(Ordering::Acquire)
    {
        begin(Kind::Testing);
        match repo.test() {
            Ok(good) => {
                update(|v| (v.record.last_test, v.record.damaged) = (at, !good));
                save_record();
                tracing::info!(good, "backup read");
            }
            // Out of reach meanwhile, or stopped: the next one tries again.
            Err(failure) => tracing::warn!("backup not read: {}", failure.code()),
        }
    }
    if result.is_ok() {
        list_snapshots();
    }
}

/// Puts all files of a backup into a new folder.
pub(super) fn restore(snapshot: Snapshot) {
    job(Kind::Restoring, move || {
        let (Some(settings), Some(home)) = (view().settings, super::home()) else {
            return;
        };
        let into = new_folder(&home, &super::text::folder_name(&snapshot.time));
        places::reopen(&settings.target);
        let done = repo(settings.target, &RUNNING).restore(&snapshot, &into, show_progress);
        update(|v| {
            v.note = Some(match done {
                Ok(()) => Note::Restored(into),
                Err(failure) => Note::Failed(failure),
            });
        });
    });
}

/// A folder that is not there yet: nothing is ever written over.
fn new_folder(home: &Path, name: &str) -> PathBuf {
    let base = home.join(niwoe_i18n::t!("Restored files"));
    let mut folder = base.join(name);
    let mut count = 2;
    while folder.symlink_metadata().is_ok() {
        folder = base.join(format!("{name} ({count})"));
        count += 1;
    }
    folder
}

fn show(path: PathBuf) {
    if let Ok(mut open) = OPEN.lock() {
        *open = Some(path);
    }
    crate::wake::wake();
}

/// Opens a backup in the file manager, read-only.
pub(super) fn browse(snapshot: Snapshot) {
    let Some(runtime) = std::env::var_os("XDG_RUNTIME_DIR") else {
        return;
    };
    let folder = Path::new(&runtime).join("niwoe-backup");
    let path = niwoe_backup::restic::shown_at(&folder, &snapshot);
    if SHOWING.load(Ordering::Acquire) && view().showing {
        return show(path);
    }
    if SHOWING.swap(true, Ordering::AcqRel) {
        return;
    }
    SHOW_RUN.reset();
    let started = thread("backup-show", move || {
        let result = show_folders(&folder, path);
        SHOWING.store(false, Ordering::Release);
        update(|v| {
            v.showing = false;
            if let Err(failure) = result {
                if failure != Failure::Cancelled {
                    v.note = Some(Note::Failed(failure));
                }
            }
        });
    });
    if !started {
        SHOWING.store(false, Ordering::Release);
    }
}

fn show_folders(folder: &Path, path: PathBuf) -> Result<(), Failure> {
    let settings = view().settings.ok_or(Failure::Other)?;
    // Left over from a session that ended hard.
    unmount(folder);
    if std::fs::create_dir_all(folder).is_err() {
        return Err(Failure::Other);
    }
    places::reopen(&settings.target);
    repo(settings.target, &SHOW_RUN).show(folder, || {
        update(|v| v.showing = true);
        show(path);
    })
}

fn unmount(folder: &Path) {
    for program in ["fusermount3", "fusermount"] {
        let done = Command::new(program)
            .args(["-u", "-z", "-q"])
            .arg(folder)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        if done.is_ok() {
            return;
        }
    }
}

pub(super) fn stop_browsing() {
    if SHOWING.load(Ordering::Acquire) {
        SHOW_RUN.cancel();
    }
}

/// How long the key can be pasted.
const LENT: std::time::Duration = std::time::Duration::from_secs(60);

/// Gives the key to the clipboard for a minute, marked as a secret so that
/// no history keeps it. Once something else is copied `wl-copy` ends itself.
fn lend_key(key: &str) {
    let child = Command::new("wl-copy")
        .args(["--sensitive", "--foreground"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .and_then(|mut child| {
            if let Some(mut input) = child.stdin.take() {
                input.write_all(key.as_bytes())?;
            }
            Ok(child)
        });
    let Ok(mut child) = child else {
        return update(|v| v.note = Some(Note::Failed(Failure::Other)));
    };
    // Without a desktop that takes it, it ends at once.
    std::thread::sleep(std::time::Duration::from_millis(200));
    if matches!(child.try_wait(), Ok(Some(status)) if !status.success()) {
        return update(|v| v.note = Some(Note::Failed(Failure::Other)));
    }
    update(|v| v.note = Some(Note::KeyCopied));
    std::thread::sleep(LENT);
    let _ = child.kill();
    let _ = child.wait();
}

/// Gives the key to the clipboard or to the printer.
pub(super) fn hand_out(key: String, print: bool) {
    thread("backup-key", move || {
        if !print {
            return lend_key(&key);
        }
        let done = Command::new("lp")
            .args(["-t", "NIWOE"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .and_then(|mut child| {
                if let Some(mut input) = child.stdin.take() {
                    input.write_all(super::text::key_page(&key).as_bytes())?;
                }
                child.wait()
            })
            .is_ok_and(|status| status.success());
        let note = if done {
            Note::KeyPrinted
        } else {
            Note::NotPrinted
        };
        update(|v| v.note = Some(note));
    });
}

pub(super) fn paste_key() {
    thread("backup-key", || {
        let mut command = Command::new("wl-paste");
        command.args(["--no-newline", "--type", "text"]);
        let timeout = std::time::Duration::from_secs(5);
        let text = crate::process::output_with_timeout(&mut command, timeout)
            .filter(|out| out.status.success())
            .and_then(|out| String::from_utf8(out.stdout).ok())
            .filter(|text| !text.trim().is_empty());
        match text {
            Some(text) => super::action::type_text(text.trim()),
            None => update(|v| v.note = Some(Note::NothingToPaste)),
        }
    });
}

/// Sleeps until something is mounted; then a backup that waits for its
/// drive goes on. Started once, and only with a backup set up.
pub(super) fn watch_drives() {
    static WATCHING: AtomicBool = AtomicBool::new(false);
    if view().settings.is_none() || WATCHING.swap(true, Ordering::AcqRel) {
        return;
    }
    thread("backup-drives", || {
        let Ok(table) = std::fs::File::open("/proc/self/mountinfo") else {
            return;
        };
        loop {
            let mut wait = libc::pollfd {
                fd: table.as_raw_fd(),
                events: libc::POLLPRI,
                revents: 0,
            };
            // SAFETY: one valid pollfd for the duration of the call.
            if unsafe { libc::poll(&mut wait, 1, -1) } < 0 {
                let error = std::io::Error::last_os_error();
                if error.kind() == std::io::ErrorKind::Interrupted {
                    continue;
                }
                return;
            }
            let v = view();
            if matches!(v.step, Step::Places { .. }) {
                list_places();
            }
            if v.record.failure != Failure::Missing.code() {
                continue;
            }
            let Some(settings) = v.settings.filter(|s| places::is_repository(&s.target)) else {
                continue;
            };
            // As if it had not been tried yet: the pause is over.
            let record = niwoe_backup::Record {
                last_try: 0,
                ..v.record
            };
            if niwoe_backup::schedule::due(&settings, &record, now()) {
                back_up();
            }
        }
    });
}
