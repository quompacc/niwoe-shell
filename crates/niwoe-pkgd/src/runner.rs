//! Runs one xbps program: fixed path and argument vector, no shell, a clean
//! environment, a fixed working directory (`/` unless the step needs
//! another), stdin from /dev/null (so xbps never gets a "yes" it was not
//! given; a new repository key is therefore never imported), its own
//! process group. Output goes to files the service follows (`follow.rs`),
//! so xbps never depends on the service staying alive; lines are cut to
//! [`MAX_LINE`].
//!
//! Stopping: the caller decides per run whether it may be stopped at all.
//! Runs that change the system get a [`Control`] nobody can cancel and no
//! time limit (`job.rs`). For the others, cancel, the time limit or a line
//! the caller wants to abort on stop the whole process group with SIGTERM,
//! SIGKILL after [`TERM_GRACE`]. As a second guard, nothing is stopped any
//! more once the line handler reports the point of no return.

use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::follow;

/// Longer lines are cut; xbps lines are short, a runaway script's are not.
pub const MAX_LINE: usize = 1024;
const PATH: &str = "/usr/bin:/usr/sbin:/bin:/sbin";
/// After SIGTERM the group gets this long before SIGKILL.
const TERM_GRACE: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub path: PathBuf,
    pub args: Vec<String>,
    /// Working directory.
    pub dir: PathBuf,
}

impl Program {
    pub fn new(path: impl Into<PathBuf>, args: Vec<String>) -> Self {
        Self {
            path: path.into(),
            args,
            dir: "/".into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stream {
    Out,
    Err,
}

/// The line handler's verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    Continue,
    /// xbps now changes the system: no more stopping.
    Committed,
    /// Stop the run (honoured only before the point of no return).
    Abort,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    Cancelled,
    TimedOut,
    Aborted,
}

#[derive(Debug)]
pub struct Finished {
    pub status: Option<ExitStatus>,
    pub stopped: Option<Stop>,
}

impl Finished {
    pub fn success(&self) -> bool {
        self.stopped.is_none() && self.status.is_some_and(|s| s.success())
    }
}

pub enum Msg {
    Line(Stream, String),
    Closed,
    Exited(Option<ExitStatus>),
    Cancel,
}

/// Cancel requests from the D-Bus side reach the running program here.
#[derive(Default)]
pub struct Control {
    inner: Mutex<ControlInner>,
}

#[derive(Default)]
struct ControlInner {
    requested: bool,
    tx: Option<Sender<Msg>>,
}

impl Control {
    fn inner(&self) -> std::sync::MutexGuard<'_, ControlInner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn request_cancel(&self) {
        let mut inner = self.inner();
        inner.requested = true;
        if let Some(tx) = &inner.tx {
            let _ = tx.send(Msg::Cancel);
        }
    }

    pub fn cancel_requested(&self) -> bool {
        self.inner().requested
    }

    fn attach(&self, tx: Sender<Msg>) -> bool {
        let mut inner = self.inner();
        inner.tx = Some(tx);
        inner.requested
    }

    fn detach(&self) {
        self.inner().tx = None;
    }
}

pub fn command(program: &Program) -> Command {
    let mut cmd = Command::new(&program.path);
    cmd.args(&program.args)
        .env_clear()
        .env("PATH", PATH)
        .env("LANG", "C")
        .env("LC_ALL", "C")
        .env("HOME", "/root")
        .current_dir(&program.dir)
        .stdin(Stdio::null())
        .process_group(0);
    cmd
}

/// Starts the program. "Text file busy" is tried again a few times: a
/// thread that forks while another one has just written the file holds a
/// copy of its descriptor until that child execs (seen in parallel tests).
fn spawn(program: &Program, out: &std::fs::File, err: &std::fs::File) -> std::io::Result<u32> {
    let mut tries = 0;
    loop {
        let mut cmd = command(program);
        cmd.stdout(Stdio::from(out.try_clone()?))
            .stderr(Stdio::from(err.try_clone()?));
        match cmd.spawn() {
            Err(e) if e.raw_os_error() == Some(libc::ETXTBSY) && tries < 5 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(20));
            }
            // The handle is not needed: the child is waited for by pid.
            other => return other.map(|child| child.id()),
        }
    }
}

/// Waits for the child `pid` and returns its status.
fn wait_pid(pid: libc::pid_t) -> Option<ExitStatus> {
    let mut status = 0;
    loop {
        // SAFETY: waits for our own child.
        let rc = unsafe { libc::waitpid(pid, &mut status, 0) };
        if rc == pid {
            return Some(ExitStatus::from_raw(status));
        }
        if rc < 0 && std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
            return None;
        }
    }
}

/// Runs `program` with its output in `output` (a directory only the
/// service may use), handing every line to `on_line`. `limit` bounds the
/// time before the point of no return; `None` is no limit.
pub fn run(
    program: &Program,
    control: &Control,
    limit: Option<Duration>,
    output: &Path,
    mut on_line: impl FnMut(Stream, &str) -> Flow,
) -> std::io::Result<Finished> {
    let (tx, rx) = mpsc::channel();
    // The follow thread runs before the child exists, so a failure to
    // start it never leaves an unfollowed xbps behind.
    let (out, err, finish) = follow::open(output)?.follow(tx.clone())?;
    let pid = match spawn(program, &out, &err) {
        Ok(pid) => pid as libc::pid_t,
        Err(e) => {
            finish.finish();
            return Err(e);
        }
    };
    drop((out, err));
    let mut state = RunState::default();
    let waiter = {
        let tx = tx.clone();
        std::thread::Builder::new()
            .name("niwoe-pkgd-wait".into())
            .spawn(move || {
                let _ = tx.send(Msg::Exited(wait_pid(pid)));
            })
    };
    if waiter.is_err() {
        // No thread for waiting: wait here. Lines are handled afterwards;
        // the program is not stopped, which is always safe.
        state.status = wait_pid(pid);
        state.status_known = true;
        finish.finish();
    }
    let started = Instant::now();
    if control.attach(tx) {
        state.stop(pid, Stop::Cancelled);
    }
    let mut closed = false;
    loop {
        if closed && state.status_known {
            break;
        }
        let msg = match state.next_wait(started, limit) {
            Some(wait) => rx.recv_timeout(wait),
            None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match msg {
            Ok(Msg::Line(stream, line)) => match on_line(stream, &line) {
                Flow::Continue => {}
                Flow::Committed => state.committed = state.stopped.is_none(),
                Flow::Abort => state.stop(pid, Stop::Aborted),
            },
            Ok(Msg::Closed) => closed = true,
            Ok(Msg::Exited(status)) => {
                state.status = status;
                state.status_known = true;
                // Leftover children may still write; what came until now
                // is read, then the run is over.
                finish.finish();
            }
            Ok(Msg::Cancel) => state.stop(pid, Stop::Cancelled),
            Err(RecvTimeoutError::Timeout) => {
                if state.stopped.is_some() {
                    kill_group(pid, libc::SIGKILL);
                    state.killed_hard = true;
                } else {
                    state.stop(pid, Stop::TimedOut);
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    control.detach();
    Ok(Finished {
        status: state.status,
        stopped: state.stopped,
    })
}

#[derive(Default)]
struct RunState {
    committed: bool,
    stopped: Option<Stop>,
    stopped_at: Option<Instant>,
    killed_hard: bool,
    status: Option<ExitStatus>,
    status_known: bool,
}

impl RunState {
    fn stop(&mut self, pid: libc::pid_t, why: Stop) {
        if self.committed || self.stopped.is_some() || self.status_known {
            return;
        }
        kill_group(pid, libc::SIGTERM);
        self.stopped = Some(why);
        self.stopped_at = Some(Instant::now());
    }

    /// How long to wait for the next message; `None` = no limit.
    fn next_wait(&self, started: Instant, limit: Option<Duration>) -> Option<Duration> {
        if self.status_known {
            return None; // only the follow thread's last lines are missing
        }
        if let Some(at) = self.stopped_at {
            return (!self.killed_hard).then(|| TERM_GRACE.saturating_sub(at.elapsed()));
        }
        if self.committed {
            return None;
        }
        limit.map(|limit| limit.saturating_sub(started.elapsed()))
    }
}

fn kill_group(pid: libc::pid_t, signal: libc::c_int) {
    // SAFETY: signals our own child's process group (pgid == pid); only
    // called while the child has not been reaped, so the id is still ours.
    unsafe {
        libc::kill(-pid, signal);
    }
}

/// Text without terminal escapes or control characters.
pub fn clean(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                // CSI: parameters until a final byte in @..~
                for c in chars.by_ref() {
                    if ('@'..='~').contains(&c) {
                        break;
                    }
                }
            }
            continue;
        }
        if c == '\t' {
            out.push(' ');
        } else if !c.is_control() {
            out.push(c);
        }
    }
    out.trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sh(script: &str) -> Program {
        Program::new("/bin/sh", vec!["-c".into(), script.into()])
    }

    /// A private output directory per test (tests run in parallel).
    pub(crate) fn out_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("niwoe-runner-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn collect(
        tag: &str,
        program: &Program,
        limit: Option<Duration>,
    ) -> (Finished, Vec<(Stream, String)>) {
        let control = Control::default();
        let mut lines = Vec::new();
        let finished = run(program, &control, limit, &out_dir(tag), |s, l| {
            lines.push((s, l.to_string()));
            Flow::Continue
        })
        .unwrap();
        (finished, lines)
    }

    const TEN: Option<Duration> = Some(Duration::from_secs(10));

    #[test]
    fn lines_from_both_streams_and_the_exit_status() {
        let (finished, lines) = collect(
            "streams",
            &sh("echo one; echo two >&2; printf 'last'; exit 3"),
            TEN,
        );
        assert_eq!(finished.status.unwrap().code(), Some(3));
        assert!(!finished.success());
        assert!(lines.contains(&(Stream::Out, "one".into())));
        assert!(lines.contains(&(Stream::Err, "two".into())));
        assert!(lines.contains(&(Stream::Out, "last".into())));
    }

    #[test]
    fn the_environment_is_fixed_and_the_directory_is_root() {
        std::env::set_var("NIWOE_PKGD_LEAK", "secret");
        let (finished, lines) = collect(
            "env",
            &sh("echo \"$NIWOE_PKGD_LEAK|$LANG|$LC_ALL|$PATH\"; pwd; read x; echo \"stdin:$x\""),
            TEN,
        );
        assert!(finished.success());
        let out: Vec<_> = lines.into_iter().map(|(_, l)| l).collect();
        assert_eq!(out[0], format!("|C|C|{PATH}"));
        assert_eq!(out[1], "/");
        assert_eq!(out[2], "stdin:");
    }

    #[test]
    fn long_lines_are_cut_and_escapes_removed() {
        let (_, lines) = collect(
            "long",
            &sh("head -c 5000 /dev/zero | tr '\\0' x; echo; printf 'a\\033[1A\\033[Kb\\tc\\n'"),
            TEN,
        );
        assert_eq!(lines[0].1.len(), MAX_LINE);
        assert_eq!(lines[1].1, "ab c");
    }

    #[test]
    fn the_time_limit_stops_a_run_before_the_point_of_no_return() {
        let started = Instant::now();
        let (finished, _) = collect("limit", &sh("sleep 30"), Some(Duration::from_millis(200)));
        assert_eq!(finished.stopped, Some(Stop::TimedOut));
        assert!(started.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn after_the_point_of_no_return_nothing_stops_the_run() {
        let control = Control::default();
        let finished = run(
            &sh("echo commit; sleep 2; echo done"),
            &control,
            Some(Duration::from_secs(1)),
            &out_dir("commit"),
            |_, line| {
                if line == "commit" {
                    control.request_cancel();
                    Flow::Committed
                } else {
                    Flow::Continue
                }
            },
        )
        .unwrap();
        assert_eq!(finished.stopped, None);
        assert!(finished.success());
    }

    #[test]
    fn cancel_and_abort_stop_the_whole_group() {
        let control = Control::default();
        let finished = run(
            &sh("echo ready; sleep 30 & wait"),
            &control,
            Some(Duration::from_secs(30)),
            &out_dir("cancel"),
            |_, _| {
                control.request_cancel();
                Flow::Continue
            },
        )
        .unwrap();
        assert_eq!(finished.stopped, Some(Stop::Cancelled));

        let finished = run(
            &sh("echo locked; sleep 30"),
            &Control::default(),
            Some(Duration::from_secs(30)),
            &out_dir("abort"),
            |_, _| Flow::Abort,
        )
        .unwrap();
        assert_eq!(finished.stopped, Some(Stop::Aborted));
    }

    #[test]
    fn a_cancel_before_the_start_stops_at_once() {
        let control = Control::default();
        control.request_cancel();
        let finished = run(
            &sh("sleep 30"),
            &control,
            Some(Duration::from_secs(30)),
            &out_dir("early"),
            |_, _| Flow::Continue,
        )
        .unwrap();
        assert_eq!(finished.stopped, Some(Stop::Cancelled));
    }

    #[test]
    fn a_leftover_child_holding_the_output_does_not_hang_the_run() {
        let started = Instant::now();
        let (finished, lines) = collect("leftover", &sh("(sleep 30 &) ; echo bye"), None);
        assert!(finished.success());
        assert!(lines.contains(&(Stream::Out, "bye".into())));
        assert!(started.elapsed() < Duration::from_secs(10));
    }

    /// The finding behind the output files: a program whose reader goes
    /// away mid-run (the service crashed) must run to its end. With pipes
    /// the next write killed it with SIGPIPE.
    #[test]
    fn the_program_outlives_a_reader_that_goes_away() {
        let dir = out_dir("outlive");
        let done = dir.with_extension("done");
        let _ = std::fs::remove_file(&done);
        let script = format!(
            "echo start; sleep 1; i=0; while [ $i -lt 2000 ]; do echo line $i; i=$((i+1)); done; touch '{}'",
            done.display()
        );
        let output = follow::open(&dir).unwrap();
        let (tx, rx) = mpsc::channel();
        let (out, err, _finish) = output.follow(tx).unwrap();
        let pid = spawn(&sh(&script), &out, &err).unwrap() as libc::pid_t;
        drop((out, err));
        drop(rx); // the "service" is gone
        let status = wait_pid(pid).unwrap();
        assert!(status.success(), "{status:?}");
        assert!(done.exists());
        let text = std::fs::read_to_string(dir.join("xbps.out")).unwrap();
        assert!(text.contains("line 1999"));
        let _ = std::fs::remove_file(&done);
    }

    /// A program whose standard output is fully buffered at a pipe or
    /// file, as glibc does for xbps: nothing arrives until it exits. A
    /// cancel in the meantime is not honoured when the caller made the run
    /// unstoppable (no control, no limit) – the run decides, not the lines.
    #[test]
    fn an_unstoppable_run_ignores_cancel_even_without_any_output() {
        let job_control = Control::default();
        let started = Instant::now();
        let mut seen = Vec::new();
        // `dd` collects everything and writes once at the end, like a full
        // stdio buffer that is flushed at exit.
        let program = sh("{ echo '[*] Unpacking packages'; sleep 1; echo 'x: unpacking ...'; } | dd bs=1M iflag=fullblock 2>/dev/null");
        let finished = run(
            &program,
            &Control::default(),
            None,
            &out_dir("buffered"),
            |_, l| {
                job_control.request_cancel(); // ignored: not this run's control
                seen.push((started.elapsed(), l.to_string()));
                Flow::Continue
            },
        )
        .unwrap();
        assert!(finished.success());
        assert_eq!(finished.stopped, None);
        // Both lines came together at the end, after the sleep.
        assert_eq!(seen.len(), 2);
        assert!(seen[0].0 >= Duration::from_millis(900), "{seen:?}");
    }
}
