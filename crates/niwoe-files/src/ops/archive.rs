//! Archives: 7-Zip for most kinds, tar for its own. What comes out lies in
//! a hidden folder first and is then put in place like anything else that
//! is moved, so nothing is replaced unasked. Passwords go to 7-Zip over its
//! input: arguments can be read by every user.

use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use niwoe_i18n::t;

use super::{exists, free, Event, Run, Undo};

/// Words never shown when something is written to the log.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(pub String);

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("…")
    }
}

/// The endings of tar's archives and how each is unpacked.
const TARS: [(&str, Option<&str>); 9] = [
    (".tar", None),
    (".tar.gz", Some("-z")),
    (".tgz", Some("-z")),
    (".tar.bz2", Some("-j")),
    (".tbz2", Some("-j")),
    (".tar.xz", Some("-J")),
    (".txz", Some("-J")),
    (".tar.zst", Some("--zstd")),
    (".tzst", Some("--zstd")),
];
/// So often a running program is asked whether it should go on.
const STEP: Duration = Duration::from_millis(200);
/// What a program says about its failure is read up to here.
const SAID: usize = 16 * 1024;

/// How an attempt ended.
enum End {
    Done,
    Password,
    Failed(String),
    Stopped,
}

fn tar_kind(path: &Path) -> Option<(&'static str, Option<&'static str>)> {
    let name = path.file_name()?.to_string_lossy().to_lowercase();
    // The longer ending first: ".tar.gz" is not ".gz".
    TARS.into_iter().find(|(end, _)| name.ends_with(end))
}

/// The name without the ending of an archive.
pub fn stem(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let cut = match tar_kind(path) {
        Some((end, _)) => name.len() - end.len(),
        None => niwoe_folder::name::split(&name).0.len(),
    };
    match name.get(..cut).filter(|s| !s.is_empty()) {
        Some(stem) => stem.to_owned(),
        None => name.into_owned(),
    }
}

/// A program in the background, English, in `dir`.
fn tool(program: &str, dir: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .current_dir(dir)
        .env("LC_ALL", "C.UTF-8")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

impl Run<'_> {
    // ---- out of an archive ----

    pub(super) fn extract_all(&mut self, archives: &[PathBuf], to: &Path, own: bool) {
        let mut made = Vec::new();
        for archive in archives {
            if self.stopped() {
                break;
            }
            self.extract(archive, to, own, &mut made);
        }
        self.moved.clear();
        self.out.made.clone_from(&made);
        if !made.is_empty() {
            self.out.undo = Some(Undo::Throw(made));
        }
    }

    fn extract(&mut self, archive: &Path, to: &Path, own: bool, made: &mut Vec<PathBuf>) {
        let mut password = None;
        let mut tries = 0;
        loop {
            // Each attempt into a fresh folder.
            let part = super::place::part(&to.join("x"));
            if let Err(e) = std::fs::DirBuilder::new().mode(0o700).create(&part) {
                return self.fail(to, &e);
            }
            self.at(archive);
            let end = match tar_kind(archive) {
                Some((_, how)) => self.untar(archive, &part, how),
                None => self.unzip(archive, &part, password.take()),
            };
            match end {
                Ok(End::Done) => self.settle_in(archive, &part, to, own, made),
                Ok(End::Password) => {
                    let _ = std::fs::remove_dir_all(&part);
                    tries += 1;
                    password = self.ask_password(archive, tries > 1);
                    if password.is_some() {
                        continue;
                    }
                    self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
                }
                Ok(End::Failed(why)) => self.fail_with(archive, why),
                Ok(End::Stopped) => {}
                Err(e) => self.fail(archive, &e),
            }
            super::remove::clear(&part);
            return;
        }
    }

    /// Put what came out into its place.
    fn settle_in(
        &mut self,
        archive: &Path,
        part: &Path,
        to: &Path,
        own: bool,
        made: &mut Vec<PathBuf>,
    ) {
        let inside: Vec<PathBuf> = match std::fs::read_dir(part) {
            Ok(entries) => entries.flatten().map(|e| e.path()).collect(),
            Err(e) => return self.fail(archive, &e),
        };
        let real_dir = |p: &Path| std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir());
        // One folder is a folder of its own already.
        let single = matches!(inside.as_slice(), [one] if real_dir(one));
        let mut into = to.to_owned();
        if own && !single {
            into = to.join(stem(archive));
            if exists(&into) {
                into = free(&into);
            }
            if let Err(e) = std::fs::create_dir(&into) {
                return self.fail(&into, &e);
            }
            made.push(into.clone());
        }
        let mut new = Vec::new();
        for item in inside {
            let Some(name) = item.file_name() else {
                continue;
            };
            let mut target = into.join(name);
            if own && exists(&target) {
                target = free(&target);
            }
            let before = self.moved.len();
            self.place(&item, &target, true, &mut new);
            new.extend(self.moved[before..].iter().map(|(now, _)| now.clone()));
            if self.stopped() {
                break;
            }
        }
        if into == to {
            made.append(&mut new);
        }
    }

    fn unzip(&mut self, archive: &Path, part: &Path, password: Option<Secret>) -> io::Result<End> {
        let mut command = tool("7z", part);
        command.args(["x", "-y", "-bsp1", "-bso0", "-bse1", "--"]);
        command.arg(archive);
        self.seven(command, password, false)
    }

    /// Run 7-Zip and follow its percentages. When `packing`, a warning
    /// means that something is not in the archive.
    fn seven(
        &mut self,
        mut command: Command,
        password: Option<Secret>,
        packing: bool,
    ) -> io::Result<End> {
        command.stdout(Stdio::piped());
        if password.is_some() {
            command.stdin(Stdio::piped());
        }
        let mut child = spawn(command)?;
        if let (Some(password), Some(mut input)) = (password, child.stdin.take()) {
            // Asked twice when an archive is made.
            let line = format!("{0}\n{0}\n", password.0);
            let _ = input.write_all(line.as_bytes());
        }
        let mut said = String::new();
        self.progress.total = 100;
        self.progress.percent = true;
        let whole = match child.stdout.take() {
            Some(mut out) => self.follow(&mut out, &mut said),
            None => Ok(true),
        };
        let end = self.ended(child, whole, &said, !packing);
        self.progress = super::Progress::default();
        end
    }

    /// Read what the program says until its end; `false` when stopped.
    fn follow(
        &mut self,
        out: &mut std::process::ChildStdout,
        said: &mut String,
    ) -> io::Result<bool> {
        let mut buffer = [0u8; 4096];
        let mut last = String::new();
        loop {
            if self.stopped() {
                return Ok(false);
            }
            if !readable(out.as_raw_fd()) {
                continue;
            }
            let n = out.read(&mut buffer)?;
            if n == 0 {
                said.push_str(&last);
                return Ok(true);
            }
            for c in String::from_utf8_lossy(&buffer[..n]).chars() {
                // It writes over its own line with these.
                if !matches!(c, '\r' | '\n' | '\u{8}') {
                    last.push(c);
                    continue;
                }
                if let Some(percent) = percent(&last) {
                    self.progress.done = percent;
                    self.report();
                } else if said.len() < SAID && !last.trim().is_empty() {
                    said.push_str(&last);
                    said.push('\n');
                }
                last.clear();
            }
        }
    }

    fn ended(
        &self,
        mut child: Child,
        whole: io::Result<bool>,
        said: &str,
        lenient: bool,
    ) -> io::Result<End> {
        if !matches!(whole, Ok(true)) {
            let _ = child.kill();
            child.wait()?;
            return whole.map(|_| End::Stopped);
        }
        let status = child.wait()?;
        // 7-Zip's 1 is a warning.
        let warned = status.code() == Some(1) && !said.contains("ERROR");
        if status.success() || lenient && warned {
            return Ok(End::Done);
        }
        tracing::warn!("archive: {status}: {}", said.trim());
        let low = said.to_lowercase();
        // The second: it asked and nobody was there to answer.
        if low.contains("password") || low.contains("break signaled") {
            return Ok(End::Password);
        }
        let left_out = warned && !lenient && !low.contains("no space left");
        Ok(End::Failed(match left_out {
            true => t!("Not everything could be read, so no archive was made.").into(),
            false => why(&low).into(),
        }))
    }

    /// Feed the archive to tar: how much it took is how far it is.
    fn untar(&mut self, archive: &Path, part: &Path, how: Option<&str>) -> io::Result<End> {
        let mut file = std::fs::File::open(archive)?;
        self.progress.total = file.metadata()?.len();
        self.progress.done = 0;
        let mut command = tool("tar", part);
        command.args(["-x", "--no-same-owner", "--no-same-permissions", "-f", "-"]);
        command
            .args(how)
            .stdin(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = spawn(command)?;
        let words = listen(&mut child);
        let whole = match child.stdin.take() {
            Some(input) => self.pump(&mut file, input),
            None => Ok(true),
        };
        let said = words.join().unwrap_or_default();
        self.ended(child, whole, &said, false)
    }

    /// All of `from` into `to`; `false` when stopped. A program that ends
    /// early has its own reason.
    fn pump(&mut self, from: &mut impl Read, mut to: ChildStdin) -> io::Result<bool> {
        let mut buffer = vec![0; 256 * 1024];
        loop {
            if self.stopped() {
                return Ok(false);
            }
            let n = from.read(&mut buffer)?;
            if n == 0 {
                return Ok(true);
            }
            match to.write_all(&buffer[..n]) {
                Err(e) if e.kind() == io::ErrorKind::BrokenPipe => return Ok(true),
                done => done?,
            }
            self.progress.done += n as u64;
            self.report();
        }
    }

    fn ask_password(&mut self, archive: &Path, wrong: bool) -> Option<Secret> {
        let (reply, answer) = mpsc::channel();
        let name = archive.file_name().unwrap_or_default().to_string_lossy();
        (self.tell)(Event::Password(name.into_owned(), wrong, reply));
        answer.recv().ok().flatten()
    }

    // ---- into an archive ----

    /// Pack `items`, all of one folder, into the new file `to`; its ending
    /// says the kind.
    pub(super) fn pack(&mut self, items: &[PathBuf], to: &Path, password: Option<Secret>) {
        let Some(dir) = items.first().and_then(|i| i.parent()) else {
            return;
        };
        let part = super::place::part(to);
        self.at(to);
        let end = match tar_kind(to) {
            Some(_) => self.tar(items, dir, &part),
            None => {
                let mut command = tool("7z", dir);
                command.args(["a", "-y", "-bsp1", "-bso0", "-bse1", "-snl", "-spd"]);
                let zip = to.extension().is_some_and(|e| e == "zip");
                command.arg(if zip { "-tzip" } else { "-t7z" });
                if password.is_some() {
                    // Asks for it; the names in a 7z are hidden as well.
                    command.arg("-p");
                    command.arg(if zip { "-mem=AES256" } else { "-mhe=on" });
                }
                command
                    .arg("--")
                    .arg(&part)
                    .args(items.iter().map(|i| here(i)));
                self.seven(command, password, true)
            }
        };
        let mut made = false;
        let done = match end {
            Ok(End::Done) => niwoe_sys::rename::new(&part, to).map(|()| made = true),
            Ok(End::Failed(why)) => {
                self.fail_with(to, why);
                Ok(())
            }
            Ok(End::Password) => Err(io::ErrorKind::InvalidInput.into()),
            Ok(End::Stopped) => Ok(()),
            Err(e) => Err(e),
        };
        if let Err(e) = done {
            self.fail(to, &e);
        }
        let _ = std::fs::remove_file(&part);
        // Not something that got the name meanwhile.
        if made {
            self.out.made.push(to.to_owned());
            self.out.undo = Some(Undo::Throw(vec![to.to_owned()]));
        }
    }

    /// tar's output through gzip, counted on the way.
    fn tar(&mut self, items: &[PathBuf], dir: &Path, part: &Path) -> io::Result<End> {
        for item in items {
            self.count(item);
        }
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(part)?;
        let mut command = tool("tar", dir);
        command.args(["-c", "-f", "-", "--"]);
        command.args(items.iter().map(|i| here(i)));
        command.stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut tar = spawn(command)?;
        let words = listen(&mut tar);
        let mut command = tool("gzip", dir);
        command.args(["-c"]).stdin(Stdio::piped()).stdout(file);
        let mut gzip = spawn(command)?;
        let whole = match (tar.stdout.take(), gzip.stdin.take()) {
            (Some(mut out), Some(input)) => self.pump(&mut out, input),
            _ => Ok(true),
        };
        if matches!(whole, Ok(true)) {
            let status = gzip.wait()?;
            if !status.success() {
                let _ = tar.kill();
                tar.wait()?;
                return Err(io::Error::from_raw_os_error(libc::ENOSPC));
            }
        } else {
            let _ = gzip.kill();
            gzip.wait()?;
        }
        if whole.as_ref().is_ok_and(|w| !w) {
            let _ = tar.kill();
        }
        let said = words.join().unwrap_or_default();
        self.ended(tar, whole, &said, false)
    }
}

/// `./name`: no name is taken for an option.
fn here(item: &Path) -> PathBuf {
    Path::new(".").join(item.file_name().unwrap_or_default())
}

fn spawn(mut command: Command) -> io::Result<Child> {
    command.spawn().map_err(|e| match e.kind() {
        io::ErrorKind::NotFound => {
            let program = command.get_program().to_string_lossy();
            io::Error::other(t!("The program {name} is missing.", name = program))
        }
        _ => e,
    })
}

/// Read a program's complaints beside its work.
fn listen(child: &mut Child) -> std::thread::JoinHandle<String> {
    let words = child.stderr.take();
    std::thread::spawn(move || {
        let mut said = Vec::new();
        if let Some(mut words) = words {
            let _ = words.by_ref().take(SAID as u64).read_to_end(&mut said);
            let _ = io::copy(&mut words, &mut io::sink());
        }
        String::from_utf8_lossy(&said).into_owned()
    })
}

/// Whether there is something to read, waited for one [`STEP`].
fn readable(fd: i32) -> bool {
    let mut poll = libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: one valid entry.
    unsafe { libc::poll(&mut poll, 1, STEP.as_millis() as i32) > 0 }
}

/// " 45% 3 - name" is 45.
fn percent(line: &str) -> Option<u64> {
    let (number, _) = line.trim_start().split_once('%')?;
    number.parse().ok().filter(|n| *n <= 100)
}

/// The reason of a failure in the user's words.
fn why(said: &str) -> &'static str {
    let has = |word: &str| said.contains(word);
    match () {
        _ if has("no space left") => t!("There is no room left."),
        _ if has("unsupported method") => t!("This kind of archive cannot be opened."),
        _ if has("permission denied") => t!("Access is not allowed."),
        _ if has("not archive") || has("cannot open the file as") || has("does not look like") => {
            t!("This is not an archive, or it is damaged.")
        }
        _ => t!("The archive is damaged."),
    }
}
