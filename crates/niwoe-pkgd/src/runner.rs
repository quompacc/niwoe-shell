//! Runs one xbps program: fixed path and argument vector, no shell, a clean
//! environment, `/` as working directory, stdin from /dev/null (so xbps
//! never gets a "yes" it was not given; a new repository key is therefore
//! never imported), its own process group, lines cut to [`MAX_LINE`].
//!
//! Stopping: a run may be stopped (cancel, time limit, a line the caller
//! wants to abort on) only while the line handler has not reported the
//! point of no return – the first line where xbps starts to change the
//! system. After that the run is waited for, however long it takes: a
//! killed unpack leaves a half-updated system, which is worse than a slow
//! one.

use std::io::{BufRead, BufReader, Read};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Longer lines are cut; xbps lines are short, a runaway script's are not.
pub const MAX_LINE: usize = 1024;
const PATH: &str = "/usr/bin:/usr/sbin:/bin:/sbin";
/// After SIGTERM the group gets this long before SIGKILL.
const TERM_GRACE: Duration = Duration::from_secs(5);
/// After the program exits, its pipes may stay open in a leftover child.
const PIPE_GRACE: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub path: PathBuf,
    pub args: Vec<String>,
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
    pub committed: bool,
}

impl Finished {
    pub fn success(&self) -> bool {
        self.stopped.is_none() && self.status.is_some_and(|s| s.success())
    }
}

enum Msg {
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
    pub fn request_cancel(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.requested = true;
            if let Some(tx) = &inner.tx {
                let _ = tx.send(Msg::Cancel);
            }
        }
    }

    pub fn cancel_requested(&self) -> bool {
        self.inner.lock().map(|i| i.requested).unwrap_or(false)
    }

    fn attach(&self, tx: Sender<Msg>) -> bool {
        self.inner
            .lock()
            .map(|mut inner| {
                inner.tx = Some(tx);
                inner.requested
            })
            .unwrap_or(false)
    }

    fn detach(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.tx = None;
        }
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
        .current_dir("/")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);
    cmd
}

/// Starts the program. "Text file busy" is tried again a few times: a
/// thread that forks while another one has just written the file holds a
/// copy of its descriptor until that child execs (seen in parallel tests).
fn spawn(program: &Program) -> std::io::Result<std::process::Child> {
    let mut tries = 0;
    loop {
        match command(program).spawn() {
            Err(e) if e.raw_os_error() == Some(libc::ETXTBSY) && tries < 5 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(20));
            }
            other => return other,
        }
    }
}

/// Runs `program`, handing every line to `on_line`. `limit` bounds the
/// time before the point of no return.
pub fn run(
    program: &Program,
    control: &Control,
    limit: Duration,
    mut on_line: impl FnMut(Stream, &str) -> Flow,
) -> std::io::Result<Finished> {
    let mut child = spawn(program)?;
    let pid = child.id() as libc::pid_t;
    let (tx, rx) = mpsc::channel();
    for (stream, pipe) in [
        (
            Stream::Out,
            child
                .stdout
                .take()
                .map(|p| Box::new(p) as Box<dyn Read + Send>),
        ),
        (
            Stream::Err,
            child
                .stderr
                .take()
                .map(|p| Box::new(p) as Box<dyn Read + Send>),
        ),
    ] {
        let tx = tx.clone();
        match pipe {
            Some(pipe) => {
                std::thread::spawn(move || read_lines(pipe, stream, &tx));
            }
            None => {
                let _ = tx.send(Msg::Closed);
            }
        }
    }
    {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let status = child.wait().ok();
            let _ = tx.send(Msg::Exited(status));
        });
    }
    let started = Instant::now();
    let mut state = RunState::default();
    if control.attach(tx) {
        state.stop(pid, Stop::Cancelled);
    }
    let mut open = 2;
    let mut exited_at: Option<Instant> = None;
    loop {
        if open == 0 && state.status_known {
            break;
        }
        let wait = state.next_wait(started, limit, exited_at);
        let msg = match wait {
            Some(wait) => rx.recv_timeout(wait),
            None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match msg {
            Ok(Msg::Line(stream, line)) => match on_line(stream, &line) {
                Flow::Continue => {}
                Flow::Committed => state.committed = state.stopped.is_none(),
                Flow::Abort => state.stop(pid, Stop::Aborted),
            },
            Ok(Msg::Closed) => open -= 1,
            Ok(Msg::Exited(status)) => {
                state.status = status;
                state.status_known = true;
                exited_at = Some(Instant::now());
            }
            Ok(Msg::Cancel) => state.stop(pid, Stop::Cancelled),
            Err(RecvTimeoutError::Timeout) => {
                if exited_at.is_some() {
                    break; // a leftover child holds the pipes
                } else if state.stopped.is_some() {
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
        committed: state.committed,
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
    fn next_wait(
        &self,
        started: Instant,
        limit: Duration,
        exited_at: Option<Instant>,
    ) -> Option<Duration> {
        if let Some(at) = exited_at {
            return Some(PIPE_GRACE.saturating_sub(at.elapsed()));
        }
        if let Some(at) = self.stopped_at {
            return (!self.killed_hard).then(|| TERM_GRACE.saturating_sub(at.elapsed()));
        }
        (!self.committed).then(|| limit.saturating_sub(started.elapsed()))
    }
}

fn kill_group(pid: libc::pid_t, signal: libc::c_int) {
    // SAFETY: signals our own child's process group (pgid == pid).
    unsafe {
        libc::kill(-pid, signal);
    }
}

fn read_lines(pipe: Box<dyn Read + Send>, stream: Stream, tx: &Sender<Msg>) {
    let mut reader = BufReader::new(pipe);
    let mut line: Vec<u8> = Vec::with_capacity(256);
    let mut overflow = false;
    loop {
        let (consumed, done) = match reader.fill_buf() {
            Ok([]) => (0, true),
            Ok(buf) => match buf.iter().position(|&b| b == b'\n') {
                Some(pos) => {
                    take(&mut line, &buf[..pos], &mut overflow);
                    let _ = tx.send(Msg::Line(stream, clean(&line)));
                    line.clear();
                    overflow = false;
                    (pos + 1, false)
                }
                None => {
                    take(&mut line, buf, &mut overflow);
                    (buf.len(), false)
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => (0, false),
            Err(_) => (0, true),
        };
        if done {
            if !line.is_empty() {
                let _ = tx.send(Msg::Line(stream, clean(&line)));
            }
            break;
        }
        reader.consume(consumed);
    }
    let _ = tx.send(Msg::Closed);
}

fn take(line: &mut Vec<u8>, bytes: &[u8], overflow: &mut bool) {
    let room = MAX_LINE.saturating_sub(line.len());
    if bytes.len() > room {
        *overflow = true;
    }
    line.extend_from_slice(&bytes[..bytes.len().min(room)]);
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
        Program {
            path: "/bin/sh".into(),
            args: vec!["-c".into(), script.into()],
        }
    }

    fn collect(program: &Program, limit: Duration) -> (Finished, Vec<(Stream, String)>) {
        let control = Control::default();
        let mut lines = Vec::new();
        let finished = run(program, &control, limit, |s, l| {
            lines.push((s, l.to_string()));
            Flow::Continue
        })
        .unwrap();
        (finished, lines)
    }

    #[test]
    fn lines_from_both_streams_and_the_exit_status() {
        let (finished, lines) = collect(
            &sh("echo one; echo two >&2; printf 'last'; exit 3"),
            Duration::from_secs(10),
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
            &sh("echo \"$NIWOE_PKGD_LEAK|$LANG|$LC_ALL|$PATH\"; pwd; read x; echo \"stdin:$x\""),
            Duration::from_secs(10),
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
            &sh("head -c 5000 /dev/zero | tr '\\0' x; echo; printf 'a\\033[1A\\033[Kb\\tc\\n'"),
            Duration::from_secs(10),
        );
        assert_eq!(lines[0].1.len(), MAX_LINE);
        assert_eq!(lines[1].1, "ab c");
    }

    #[test]
    fn the_time_limit_stops_a_run_before_the_point_of_no_return() {
        let started = Instant::now();
        let (finished, _) = collect(&sh("sleep 30"), Duration::from_millis(200));
        assert_eq!(finished.stopped, Some(Stop::TimedOut));
        assert!(started.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn after_the_point_of_no_return_nothing_stops_the_run() {
        let control = Control::default();
        let finished = run(
            &sh("echo commit; sleep 2; echo done"),
            &control,
            Duration::from_secs(1),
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
        assert!(finished.committed);
        assert_eq!(finished.stopped, None);
        assert!(finished.success());
    }

    #[test]
    fn cancel_and_abort_stop_the_whole_group() {
        let control = Control::default();
        let finished = run(
            &sh("echo ready; sleep 30 & wait"),
            &control,
            Duration::from_secs(30),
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
            Duration::from_secs(30),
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
            Duration::from_secs(30),
            |_, _| Flow::Continue,
        )
        .unwrap();
        assert_eq!(finished.stopped, Some(Stop::Cancelled));
    }

    #[test]
    fn a_leftover_child_holding_the_pipes_does_not_hang_the_run() {
        let started = Instant::now();
        let (finished, _) = collect(&sh("(sleep 30 &) ; echo bye"), Duration::from_secs(60));
        assert!(finished.success());
        assert!(started.elapsed() < Duration::from_secs(10));
    }
}
