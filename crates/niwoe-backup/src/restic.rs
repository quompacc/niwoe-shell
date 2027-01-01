//! The calls of restic. The key goes to it in a file or its environment,
//! never on the command line, where every account could read it.

use crate::{Every, Keep, TAG};
use serde::Deserialize;
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

/// Why a run failed. The code is what [`crate::Record`] keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// restic itself is not installed.
    NoRestic,
    /// The place is not there: drive unplugged, server off.
    Missing,
    WrongKey,
    /// Another run holds the backup.
    Busy,
    Full,
    ReadOnly,
    Cancelled,
    /// The session ended in the middle of it.
    CutOff,
    /// restic was killed, mostly for its memory.
    Killed,
    Other,
}

const CODES: [(Failure, &str); 10] = [
    (Failure::NoRestic, "no-restic"),
    (Failure::Missing, "missing"),
    (Failure::WrongKey, "wrong-key"),
    (Failure::Busy, "busy"),
    (Failure::Full, "full"),
    (Failure::ReadOnly, "read-only"),
    (Failure::Cancelled, "cancelled"),
    (Failure::CutOff, "cut-off"),
    (Failure::Killed, "killed"),
    (Failure::Other, "failed"),
];

impl Failure {
    pub fn code(self) -> &'static str {
        CODES
            .iter()
            .find(|(f, _)| *f == self)
            .map_or("failed", |(_, code)| code)
    }

    pub fn from_code(code: &str) -> Option<Self> {
        CODES.iter().find(|(_, c)| *c == code).map(|(f, _)| *f)
    }

    fn from_exit(code: Option<i32>, errors: &str) -> Self {
        let text = errors.to_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| text.contains(w));
        match code {
            Some(10) => Self::Missing,
            Some(11) => Self::Busy,
            Some(12) => Self::WrongKey,
            // What the user stopped never gets here (`run`).
            Some(130) | None => Self::Killed,
            _ if has(&["no space left", "quota exceeded"]) => Self::Full,
            _ if has(&["read-only file system", "permission denied"]) => Self::ReadOnly,
            _ if has(&["not connected", "host is down", "no such device"]) => Self::Missing,
            _ => Self::Other,
        }
    }
}

/// How far a run is.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Progress {
    pub fraction: f32,
    pub done: u64,
    pub total: u64,
}

/// One backup in the repository.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Snapshot {
    #[serde(rename = "short_id")]
    pub id: String,
    /// "2026-12-23T14:13:35.708490122+01:00"
    pub time: String,
    #[serde(default)]
    pub paths: Vec<PathBuf>,
}

impl Snapshot {
    /// The folder that was backed up; the other paths are parts of it.
    fn whole(&self) -> Option<&Path> {
        let mut paths = self.paths.iter();
        let whole = paths.find(|p| self.paths.iter().all(|other| other.starts_with(p)));
        whole.map(PathBuf::as_path)
    }
}

/// The run going on, so that another thread can stop it.
#[derive(Default)]
pub struct Running(Mutex<(Option<i32>, bool)>);

impl Running {
    pub const fn new() -> Self {
        Self(Mutex::new((None, false)))
    }

    /// Like Ctrl+C: restic ends in good order.
    pub fn cancel(&self) {
        if let Ok(mut run) = self.0.lock() {
            run.1 = true;
            if let Some(pid) = run.0 {
                // SAFETY: the pid is cleared, under this lock, before the
                // child is reaped, so it is still its own.
                unsafe { libc::kill(pid, libc::SIGINT) };
            }
        }
    }

    /// Before a new job: an old wish to stop does not count.
    pub fn reset(&self) {
        if let Ok(mut run) = self.0.lock() {
            run.1 = false;
        }
    }

    fn cancelled(&self) -> bool {
        self.0.lock().is_ok_and(|run| run.1)
    }

    fn begin(&self, child: &Child) {
        if let Ok(mut run) = self.0.lock() {
            run.0 = Some(child.id() as i32);
            if run.1 {
                // SAFETY: a child of ours that is not reaped yet.
                unsafe { libc::kill(child.id() as i32, libc::SIGINT) };
            }
        }
    }

    /// Waits without reaping, forgets the pid, then reaps.
    fn end(&self, child: &mut Child) -> Option<i32> {
        // SAFETY: waitid only writes into the zeroed struct we own.
        unsafe {
            let mut info = std::mem::zeroed::<libc::siginfo_t>();
            let flags = libc::WEXITED | libc::WNOWAIT;
            while libc::waitid(libc::P_PID, child.id(), &mut info, flags) != 0
                && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted
            {
            }
        }
        if let Ok(mut run) = self.0.lock() {
            run.0 = None;
        }
        child.wait().ok().and_then(|status| status.code())
    }
}

enum Key {
    File(PathBuf),
    /// Typed just now, not kept yet.
    Text(String),
}

/// A repository with its key.
pub struct Repo<'a> {
    pub path: PathBuf,
    key: Key,
    running: &'a Running,
}

impl<'a> Repo<'a> {
    pub fn new(path: PathBuf, key_file: PathBuf, running: &'a Running) -> Self {
        Self {
            path,
            key: Key::File(key_file),
            running,
        }
    }

    pub fn with_key(path: PathBuf, key: String, running: &'a Running) -> Self {
        Self {
            path,
            key: Key::Text(key),
            running,
        }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new("restic");
        for name in ["RESTIC_PASSWORD_COMMAND", "RESTIC_REPOSITORY_FILE"] {
            command.env_remove(name);
        }
        match &self.key {
            Key::File(file) => command
                .env_remove("RESTIC_PASSWORD")
                .env("RESTIC_PASSWORD_FILE", file),
            Key::Text(key) => command
                .env_remove("RESTIC_PASSWORD_FILE")
                .env("RESTIC_PASSWORD", key),
        };
        command
            .env("RESTIC_REPOSITORY", &self.path)
            .env("RESTIC_PROGRESS_FPS", "1")
            .env("LC_ALL", "C.UTF-8")
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // SAFETY: only system calls between fork and exec. The work ends
        // with the thread that waits for it and gives way to everything
        // else: nice 10, disk time only when idle (class 3).
        unsafe {
            command.pre_exec(|| {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGINT);
                libc::nice(10);
                libc::syscall(libc::SYS_ioprio_set, 1, 0, 3 << 13);
                Ok(())
            });
        }
        command
    }

    /// Runs to the end; each line of the output goes to `line`. Gives the
    /// exit code and what it complained about.
    fn run(
        &self,
        mut command: Command,
        mut line: impl FnMut(&str),
    ) -> Result<(Option<i32>, String), Failure> {
        if self.running.cancelled() {
            return Err(Failure::Cancelled);
        }
        let mut child = command.spawn().map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => Failure::NoRestic,
            _ => Failure::Other,
        })?;
        self.running.begin(&child);
        let errors = child.stderr.take().map(|mut pipe| {
            std::thread::spawn(move || {
                let mut text = Vec::new();
                let _ = pipe.by_ref().take(256 * 1024).read_to_end(&mut text);
                let _ = std::io::copy(&mut pipe, &mut std::io::sink());
                String::from_utf8_lossy(&text).into_owned()
            })
        });
        if let Some(out) = child.stdout.take() {
            for text in BufReader::new(out).split(b'\n').map_while(Result::ok) {
                line(&String::from_utf8_lossy(&text));
            }
        }
        let code = self.running.end(&mut child);
        let errors = errors.and_then(|e| e.join().ok()).unwrap_or_default();
        if self.running.cancelled() {
            return Err(Failure::Cancelled);
        }
        Ok((code, errors))
    }

    fn call(&self, command: Command, line: impl FnMut(&str)) -> Result<(), Failure> {
        match self.run(command, line)? {
            (Some(0), _) => Ok(()),
            (code, errors) => Err(Failure::from_exit(code, &errors)),
        }
    }

    /// Makes a new, empty repository; one that is there stays untouched.
    pub fn create(&self) -> Result<(), Failure> {
        self.call(self.command(&["init", "--quiet"]), |_| {})
    }

    /// Whether it is there and the key fits.
    pub fn check_key(&self) -> Result<(), Failure> {
        let args = ["cat", "config", "--no-lock", "--quiet"];
        self.call(self.command(&args), |_| {})
    }

    /// Removes what runs that were cut off left locked; restic keeps the
    /// locks of runs that are still going.
    pub fn unlock(&self) -> Result<(), Failure> {
        self.call(self.command(&["unlock", "--quiet"]), |_| {})
    }

    /// Backs up `home`; gives how many files could not be read.
    pub fn backup(
        &self,
        home: &Path,
        exclude: &[PathBuf],
        mut progress: impl FnMut(Progress),
    ) -> Result<u64, Failure> {
        let args = [
            "backup",
            "--json",
            "--tag",
            TAG,
            "--one-file-system",
            "--exclude-caches",
            "--retry-lock",
            "1m",
        ];
        let mut command = self.command(&args);
        for pattern in excludes(home, exclude, &self.path) {
            let mut arg = OsString::from("--exclude=");
            arg.push(pattern);
            command.arg(arg);
        }
        command.arg("--").arg(home);
        // restic stays on the file system of what it is given.
        command.args(crate::parts::of(home, exclude));
        let (code, errors) = self.run(command, |line| {
            if let Some(news) = parse_progress(line) {
                progress(news);
            }
        })?;
        match code {
            Some(0) => Ok(0),
            // Done, but some files could not be read.
            Some(3) => Ok(errors
                .lines()
                .filter(|l| l.contains("\"message_type\":\"error\""))
                .count()
                .max(1) as u64),
            code => Err(Failure::from_exit(code, &errors)),
        }
    }

    /// Lets go of old backups of `home` made by NIWOE and frees their space.
    /// Those of other accounts in the same place are not touched.
    pub fn clean_up(&self, home: &Path, keep: Keep, every: Every) -> Result<(), Failure> {
        let numbers = [
            ("--keep-daily", keep.days),
            ("--keep-weekly", keep.weeks),
            ("--keep-monthly", keep.months),
            // Today's hourly backups, else a mistake at noon is saved over.
            ("--keep-hourly", if every == Every::Hour { 24 } else { 0 }),
        ];
        let mut args = vec!["forget", "--quiet", "--prune", "--tag", TAG];
        args.extend(["--group-by", "host", "--keep-last", "1"]);
        args.extend(["--retry-lock", "1m"]);
        let numbers: Vec<(&str, String)> = numbers
            .iter()
            .filter(|(_, n)| *n > 0)
            .map(|(name, n)| (*name, n.to_string()))
            .collect();
        for (name, number) in &numbers {
            args.extend([*name, number.as_str()]);
        }
        let mut command = self.command(&args);
        command.arg("--path").arg(home);
        self.call(command, |_| {})
    }

    /// Whether everything is there and a part of it, chosen anew each time,
    /// can be read. `false`: the backup is damaged.
    pub fn test(&self) -> Result<bool, Failure> {
        let args = [
            "check",
            "--quiet",
            "--read-data-subset=1G",
            "--retry-lock",
            "1m",
        ];
        match self.run(self.command(&args), |_| {})? {
            (Some(0), _) => Ok(true),
            // It says the same when the drive or the server went away, or
            // when a file may not be read
            (code, errors) if errors.contains("repository contains errors") => {
                match Failure::from_exit(code, &errors) {
                    Failure::Other => {}
                    other => return Err(other),
                }
                if !crate::places::is_repository(&self.path) {
                    return Err(Failure::Missing);
                }
                self.check_key().map(|()| false)
            }
            (code, errors) => Err(Failure::from_exit(code, &errors)),
        }
    }

    /// All backups in the repository, newest first.
    pub fn snapshots(&self) -> Result<Vec<Snapshot>, Failure> {
        let mut text = String::new();
        let args = ["snapshots", "--json", "--no-lock"];
        self.call(self.command(&args), |line| text.push_str(line))?;
        let mut list: Vec<Snapshot> = serde_json::from_str(&text).map_err(|_| Failure::Other)?;
        list.reverse();
        Ok(list)
    }

    /// Puts all of a backup into the new folder `into`.
    pub fn restore(
        &self,
        snapshot: &Snapshot,
        into: &Path,
        mut progress: impl FnMut(Progress),
    ) -> Result<(), Failure> {
        let mut from = OsString::from(&snapshot.id);
        // One folder was backed up: its content, without the way to it.
        if let Some(folder) = snapshot.whole() {
            from.push(":");
            from.push(folder);
        }
        let mut command = self.command(&["restore", "--json", "--no-lock", "--target"]);
        command.arg(into).arg("--").arg(from);
        self.call(command, |line| {
            if let Some(news) = parse_progress(line) {
                progress(news);
            }
        })
    }

    /// Shows all backups as folders below `folder` until it is cancelled or
    /// unmounted; `ready` runs once they can be opened.
    pub fn show(&self, folder: &Path, ready: impl FnOnce()) -> Result<(), Failure> {
        let mut command = self.command(&["mount", "--no-lock"]);
        command.arg("--").arg(folder);
        let mut ready = Some(ready);
        self.call(command, |line| {
            if line.starts_with("Now serving") {
                if let Some(ready) = ready.take() {
                    ready();
                }
            }
        })
    }
}

/// Where a backup is below the folder of [`Repo::show`].
pub fn shown_at(folder: &Path, snapshot: &Snapshot) -> PathBuf {
    let base = folder.join("ids").join(&snapshot.id);
    match snapshot.whole() {
        Some(path) => base.join(path.strip_prefix("/").unwrap_or(path)),
        None => base,
    }
}

/// Caches, the trash and what programs can make again, the chosen folders,
/// and the backup itself.
fn excludes(home: &Path, chosen: &[PathBuf], target: &Path) -> Vec<OsString> {
    const ALWAYS: [&str; 5] = [
        ".cache",
        ".local/share/Trash",
        ".local/share/containers",
        ".local/share/gvfs-metadata",
        ".thumbnails",
    ];
    let mut list: Vec<OsString> = ALWAYS.iter().map(|dir| literal(&home.join(dir))).collect();
    let mut apps = literal(&home.join(".var/app"));
    apps.push("/*/cache");
    list.push(apps);
    list.extend(chosen.iter().map(|dir| literal(dir)));
    list.push(literal(target));
    list
}

/// A path as a pattern that means only itself.
fn literal(path: &Path) -> OsString {
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    let mut out = Vec::new();
    for byte in path.as_os_str().as_bytes() {
        if b"*?[]\\".contains(byte) {
            out.push(b'\\');
        }
        out.push(*byte);
    }
    OsString::from_vec(out)
}

fn parse_progress(line: &str) -> Option<Progress> {
    #[derive(Deserialize)]
    struct Status {
        message_type: String,
        #[serde(default)]
        percent_done: f32,
        #[serde(default, alias = "bytes_restored")]
        bytes_done: u64,
        #[serde(default)]
        total_bytes: u64,
    }
    let status: Status = serde_json::from_str(line).ok()?;
    (status.message_type == "status").then(|| Progress {
        fraction: status.percent_done.clamp(0.0, 1.0),
        done: status.bytes_done,
        total: status.total_bytes,
    })
}
