//! Where pacman writes its output: two files in a directory only root can
//! read and write, followed by a thread that wakes on inotify.
//!
//! Why files and not pipes: when the service dies (crash, OOM, killed),
//! the read ends of pipes close and the next write of pacman – or of a
//! package's INSTALL script – gets SIGPIPE or EPIPE in the middle of the
//! transaction. A file never closes on the reader's side, so pacman runs to
//! its end on its own whatever happens to the service.
//!
//! The thread reads what was added since the last read whenever inotify
//! reports a change, so nothing polls. Like a pipe, a regular file makes
//! glibc buffer pacman's standard output in blocks; lines can arrive late.
//! Nothing that keeps the system safe depends on when a line arrives.

use std::ffi::CString;
use std::fs::File;
use std::io::{self, Read};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::path::Path;
use std::sync::mpsc::Sender;

use crate::runner::{clean, Msg, Stream, MAX_LINE};

const OUT_NAME: &str = "pacman.out";
const ERR_NAME: &str = "pacman.err";

/// The child's ends (standard output and error) and what follows them.
pub struct Output {
    pub stdout: File,
    pub stderr: File,
    follower: Follower,
}

struct Follower {
    out: File,
    err: File,
    /// `None` when the user's inotify instances are used up: the output
    /// is then read once, when the program has exited.
    inotify: Option<OwnedFd>,
}

/// Tells the follow thread that the program has exited: it reads what is
/// left and reports `Closed`.
pub struct Finish {
    wake: OwnedFd,
}

impl Finish {
    pub fn finish(&self) {
        let byte = [1u8];
        // SAFETY: writes one byte to our own pipe.
        unsafe {
            libc::write(self.wake.as_raw_fd(), byte.as_ptr().cast(), 1);
        }
    }
}

fn cvt(rc: libc::c_int) -> io::Result<libc::c_int> {
    if rc < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(rc)
    }
}

fn owned(fd: libc::c_int) -> io::Result<OwnedFd> {
    // SAFETY: a descriptor just returned by the kernel, owned by nobody else.
    cvt(fd).map(|fd| unsafe { OwnedFd::from_raw_fd(fd) })
}

/// The output directory: created 0700 when missing; it must be a real
/// directory of the service's user that nobody else can read or write
/// (a mode with group or other bits is set back to 0700 on the open fd).
pub fn prepare_dir(dir: &Path) -> io::Result<OwnedFd> {
    match std::fs::symlink_metadata(dir) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            use std::os::unix::fs::DirBuilderExt;
            match std::fs::DirBuilder::new().mode(0o700).create(dir) {
                Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return Err(e),
                _ => {}
            }
        }
        Err(e) => return Err(e),
        Ok(_) => {}
    }
    let c = CString::new(dir.as_os_str().as_encoded_bytes())?;
    // SAFETY: plain open(2).
    let fd = owned(unsafe {
        libc::open(
            c.as_ptr(),
            libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
        )
    })?;
    // SAFETY: fstat on our own fd.
    let mut st: libc::stat = unsafe { std::mem::zeroed() };
    cvt(unsafe { libc::fstat(fd.as_raw_fd(), &mut st) })?;
    // SAFETY: geteuid has no preconditions.
    if st.st_uid != unsafe { libc::geteuid() } {
        return Err(io::Error::other(format!(
            "{} gehört nicht dem Dienst",
            dir.display()
        )));
    }
    if st.st_mode & 0o077 != 0 {
        // SAFETY: fchmod on the fd we checked, not on the path.
        cvt(unsafe { libc::fchmod(fd.as_raw_fd(), 0o700) })?;
    }
    Ok(fd)
}

fn open_at(dir: &OwnedFd, name: &str, flags: libc::c_int) -> io::Result<File> {
    let c = CString::new(name)?;
    // SAFETY: openat relative to our directory fd; never follows a link.
    let fd = owned(unsafe {
        libc::openat(
            dir.as_raw_fd(),
            c.as_ptr(),
            flags | libc::O_NOFOLLOW | libc::O_CLOEXEC,
            0o600 as libc::c_uint,
        )
    })?;
    Ok(File::from(fd))
}

/// Opens (and empties) the two output files in `dir` and watches them.
pub fn open(dir: &Path) -> io::Result<Output> {
    let dirfd = prepare_dir(dir)?;
    let write = libc::O_WRONLY | libc::O_CREAT | libc::O_TRUNC | libc::O_APPEND;
    let stdout = open_at(&dirfd, OUT_NAME, write)?;
    let stderr = open_at(&dirfd, ERR_NAME, write)?;
    let out = open_at(&dirfd, OUT_NAME, libc::O_RDONLY)?;
    let err = open_at(&dirfd, ERR_NAME, libc::O_RDONLY)?;
    let inotify = watch(dir)
        .map_err(|e| tracing::warn!("inotify: {e}; output at the end"))
        .ok();
    Ok(Output {
        stdout,
        stderr,
        follower: Follower { out, err, inotify },
    })
}

/// An inotify instance that reports changes of both files.
fn watch(dir: &Path) -> io::Result<OwnedFd> {
    // SAFETY: inotify_init1 has no preconditions.
    let inotify = owned(unsafe { libc::inotify_init1(libc::IN_CLOEXEC | libc::IN_NONBLOCK) })?;
    for name in [OUT_NAME, ERR_NAME] {
        let path = CString::new(dir.join(name).into_os_string().into_encoded_bytes())?;
        // SAFETY: adds a watch on a path we just created.
        cvt(unsafe {
            libc::inotify_add_watch(
                inotify.as_raw_fd(),
                path.as_ptr(),
                libc::IN_MODIFY | libc::IN_DONT_FOLLOW,
            )
        })?;
    }
    Ok(inotify)
}

impl Output {
    /// Starts the follow thread. The writing ends stay in `self` for the
    /// child; the caller drops them once the child has them.
    pub fn follow(self, tx: Sender<Msg>) -> io::Result<(File, File, Finish)> {
        let mut fds = [0 as libc::c_int; 2];
        // SAFETY: pipe2 fills two descriptors we own.
        cvt(unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) })?;
        // SAFETY: both were just created by pipe2.
        let (wake_rx, wake_tx) =
            unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) };
        let follower = self.follower;
        std::thread::Builder::new()
            .name("niwoe-pkgd-out".into())
            .spawn(move || follower.run(&wake_rx, &tx))?;
        Ok((self.stdout, self.stderr, Finish { wake: wake_tx }))
    }
}

impl Follower {
    fn run(mut self, wake: &OwnedFd, tx: &Sender<Msg>) {
        let mut out = Lines::default();
        let mut err = Lines::default();
        let mut finishing = false;
        loop {
            drain(&mut self.out, &mut out, Stream::Out, tx);
            drain(&mut self.err, &mut err, Stream::Err, tx);
            if finishing {
                break;
            }
            let mut fds = [
                libc::pollfd {
                    fd: wake.as_raw_fd(),
                    events: libc::POLLIN,
                    revents: 0,
                },
                libc::pollfd {
                    fd: self.inotify.as_ref().map_or(-1, |fd| fd.as_raw_fd()),
                    events: libc::POLLIN,
                    revents: 0,
                },
            ];
            // SAFETY: poll on descriptors we own (a negative one is
            // skipped), no time limit.
            let rc = unsafe { libc::poll(fds.as_mut_ptr(), 2, -1) };
            if rc < 0 {
                if io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                finishing = true; // read what is there and stop
                continue;
            }
            if fds[1].revents != 0 {
                if let Some(inotify) = &self.inotify {
                    // The events only wake us; what changed is read above.
                    let mut buf = [0u8; 4096];
                    // SAFETY: reads into our buffer from our non-blocking fd.
                    while unsafe {
                        libc::read(inotify.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len())
                    } > 0
                    {}
                }
            }
            // Written to, or closed when the run ends without a word.
            if fds[0].revents != 0 {
                finishing = true;
            }
        }
        for (lines, stream) in [(&mut out, Stream::Out), (&mut err, Stream::Err)] {
            if let Some(line) = lines.rest() {
                let _ = tx.send(Msg::Line(stream, line));
            }
        }
        let _ = tx.send(Msg::Closed);
    }
}

/// Reads everything added to `file` since the last call.
fn drain(file: &mut File, lines: &mut Lines, stream: Stream, tx: &Sender<Msg>) {
    let mut buf = [0u8; 8192];
    loop {
        match file.read(&mut buf) {
            Ok(0) => return,
            Ok(n) => lines.push(&buf[..n], |line| {
                let _ = tx.send(Msg::Line(stream, line));
            }),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => return,
        }
    }
}

/// Splits bytes into lines of at most [`MAX_LINE`] bytes (the rest of a
/// longer line is dropped).
#[derive(Default)]
pub struct Lines {
    line: Vec<u8>,
}

impl Lines {
    pub fn push(&mut self, mut bytes: &[u8], mut emit: impl FnMut(String)) {
        while let Some(pos) = bytes.iter().position(|&b| b == b'\n') {
            self.take(&bytes[..pos]);
            emit(clean(&self.line));
            self.line.clear();
            bytes = &bytes[pos + 1..];
        }
        self.take(bytes);
    }

    fn take(&mut self, bytes: &[u8]) {
        let room = MAX_LINE.saturating_sub(self.line.len());
        self.line.extend_from_slice(&bytes[..bytes.len().min(room)]);
    }

    /// A last line without a newline.
    pub fn rest(&mut self) -> Option<String> {
        (!self.line.is_empty()).then(|| {
            let line = clean(&self.line);
            self.line.clear();
            line
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};

    fn temp(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("niwoe-follow-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn lines_are_split_cut_and_cleaned() {
        let mut lines = Lines::default();
        let mut got = Vec::new();
        lines.push(b"one\ntw", |l| got.push(l));
        lines.push(b"o\x1b[K\n", |l| got.push(l));
        lines.push(&vec![b'x'; 3000], |l| got.push(l));
        lines.push(b"\nlast", |l| got.push(l));
        assert_eq!(got[..2], ["one".to_string(), "two".to_string()]);
        assert_eq!(got[2].len(), MAX_LINE);
        assert_eq!(lines.rest().as_deref(), Some("last"));
        assert_eq!(lines.rest(), None);
    }

    fn follow_writes(dir: &Path, watch: bool) -> Vec<String> {
        use std::io::Write;
        let mut output = open(dir).unwrap();
        if !watch {
            output.follower.inotify = None;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let (mut out, mut err, finish) = output.follow(tx).unwrap();
        out.write_all(b"one\ntwo").unwrap();
        err.write_all(b"oops\n").unwrap();
        if watch {
            // Live: the first line comes before the end.
            match rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap() {
                Msg::Line(Stream::Out, line) | Msg::Line(Stream::Err, line) => {
                    assert!(line == "one" || line == "oops", "{line}")
                }
                _ => panic!("no line"),
            }
        }
        finish.finish();
        let mut lines = Vec::new();
        for msg in rx {
            match msg {
                Msg::Line(_, line) => lines.push(line),
                Msg::Closed => break,
                _ => {}
            }
        }
        lines
    }

    #[test]
    fn output_is_followed_live_and_without_inotify_at_the_end() {
        let dir = temp("live");
        let live = follow_writes(&dir, true);
        assert_eq!(live.len(), 2, "{live:?}");
        assert!(live.contains(&"two".to_string()));
        let late = follow_writes(&dir, false);
        assert_eq!(late.len(), 3, "{late:?}");
        for line in ["one", "two", "oops"] {
            assert!(late.contains(&line.to_string()));
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_directory_is_private_and_links_are_refused() {
        let root = temp("dir");
        std::fs::create_dir_all(&root).unwrap();
        let dir = root.join("out");
        std::fs::create_dir(&dir).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        prepare_dir(&dir).unwrap();
        assert_eq!(std::fs::metadata(&dir).unwrap().mode() & 0o777, 0o700);
        let link = root.join("link");
        std::os::unix::fs::symlink(&dir, &link).unwrap();
        assert!(prepare_dir(&link).is_err());
        // A planted link in place of an output file is not followed.
        std::os::unix::fs::symlink("/etc/hostname", dir.join(OUT_NAME)).unwrap();
        assert!(open(&dir).is_err());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
