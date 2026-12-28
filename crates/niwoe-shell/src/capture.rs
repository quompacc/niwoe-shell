//! Screenshots and screen recordings (Print, the camera in the bar,
//! `niwoe-ctl screenshot`).
//!
//! The shell starts the tool `niwoe-screenshot`, a process of its own, and
//! reads its one result line (`niwoe_ctl::screenshot::Outcome`). A photo
//! becomes a notice; a video starts `wf-recorder`, which the shell owns:
//! the bar shows the recording with its time, and Print (or the mark in
//! the bar) ends it with SIGINT, so the file is finished cleanly. Both
//! children are watched through a pidfd, not polled; the only timer is
//! the recording's second, and only while it runs.

use niwoe_i18n::t;
use std::io::Read;
use std::os::fd::{AsFd, AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

use niwoe_ctl::screenshot::{self, Encoder, Outcome, Start};
use smithay_client_toolkit::reexports::calloop::{
    generic::Generic,
    timer::{TimeoutAction, Timer},
    Interest, LoopHandle, Mode, PostAction, RegistrationToken,
};
use wayland_client::QueueHandle;

use crate::wayland::{NiwoeShell, RepaintReason};

const TOOL: &str = "niwoe-screenshot";
/// A recorder that ends this soon did not record (wrong device, no
/// encoder): its end is a failure even with status 0.
const QUICK_END: Duration = Duration::from_secs(1);
/// The card's encoder needs a moment to say no; within this time the
/// recording starts again on the processor.
const ENCODER_TRIAL: Duration = Duration::from_secs(3);
const SECOND: Duration = Duration::from_secs(1);

#[derive(Default)]
pub(crate) struct Capture {
    handle: Option<LoopHandle<'static, NiwoeShell>>,
    qh: Option<QueueHandle<NiwoeShell>>,
    /// The open tool, and earlier ones still offering their photo in the
    /// clipboard.
    tools: Vec<Tool>,
    recording: Option<Recording>,
}

/// A tool process: its result line arrives on `stdout`.
struct Tool {
    child: Child,
    stdout: Option<ChildStdout>,
    line: Vec<u8>,
    answered: bool,
    /// Watches `stdout` until the line is in. The pidfd watch removes
    /// itself when the process ends.
    output: Option<RegistrationToken>,
}

/// What to record, kept for a second try with the other encoder.
struct Job {
    what: Start,
    output: String,
    region: screenshot::Region,
    audio: bool,
    encoder: Encoder,
}

struct Recording {
    child: Child,
    job: Job,
    path: PathBuf,
    started: Instant,
    stopping: bool,
    /// When Print asked it to end: the length of the video.
    stopped: Option<Instant>,
    /// The per-second redraw of the bar.
    timer: Option<RegistrationToken>,
}

impl Capture {
    /// Called once, after the shell is built.
    pub(crate) fn install(
        &mut self,
        handle: LoopHandle<'static, NiwoeShell>,
        qh: QueueHandle<NiwoeShell>,
    ) {
        self.handle = Some(handle);
        self.qh = Some(qh);
    }

    /// Whole seconds of the running recording, for the bar.
    pub(crate) fn recording_seconds(&self) -> Option<u32> {
        self.recording
            .as_ref()
            .map(|r| r.started.elapsed().as_secs().min(u32::MAX as u64) as u32)
    }

    /// Run `command` with the session's environment and call `ended` with
    /// its success once it ends (pidfd, no polling). False when it did not
    /// start.
    /// The event loop, once installed.
    pub(crate) fn loop_handle(&self) -> Option<&LoopHandle<'static, NiwoeShell>> {
        self.handle.as_ref()
    }

    pub(crate) fn run_checked(
        &self,
        mut command: Command,
        ended: impl FnOnce(&mut NiwoeShell, bool) + 'static,
    ) -> bool {
        let Some(handle) = &self.handle else {
            return false;
        };
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .envs(crate::session_env::vars().iter().map(|(k, v)| (*k, v)))
            .envs(crate::session_env::cursor_vars())
            .process_group(0);
        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(error) => {
                tracing::warn!("{:?} not started: {error}", command.get_program());
                return false;
            }
        };
        watch_exit(handle, child.id(), move |shell| {
            let ok = child.wait().is_ok_and(|s| s.success());
            ended(shell, ok);
        });
        true
    }

    fn tool(&mut self, pid: u32) -> Option<&mut Tool> {
        self.tools.iter_mut().find(|t| t.child.id() == pid)
    }

    fn forget(&self, token: Option<RegistrationToken>) {
        if let (Some(handle), Some(token)) = (&self.handle, token) {
            handle.remove(token);
        }
    }
}

impl Tool {
    /// Read what is there; true once the line is complete or the pipe
    /// ended.
    fn read(&mut self) -> bool {
        let Some(stdout) = self.stdout.as_mut() else {
            return true;
        };
        let mut chunk = [0u8; 512];
        loop {
            match stdout.read(&mut chunk) {
                Ok(0) => return true,
                Ok(n) => {
                    self.line.extend_from_slice(&chunk[..n]);
                    if self.line.contains(&b'\n') || self.line.len() > niwoe_ctl::MAX_LINE * 4 {
                        return true;
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => return false,
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => return true,
            }
        }
    }
}

impl NiwoeShell {
    /// Print, the camera, `niwoe-ctl screenshot`: end a recording, or open
    /// the tool (once).
    pub(crate) fn screenshot(&mut self, what: Start) -> Result<(), String> {
        if let Some(recording) = self.capture.recording.as_mut() {
            if !recording.stopping {
                recording.stopping = true;
                recording.stopped = Some(Instant::now());
                tracing::info!("ending the screen recording");
                // SAFETY: a signal to our own, not yet reaped child.
                unsafe { libc::kill(recording.child.id() as libc::pid_t, libc::SIGINT) };
            }
            return Ok(());
        }
        if self.capture.tools.iter().any(|t| !t.answered) {
            return Ok(());
        }
        let mut command = Command::new(TOOL);
        command
            .args(["--start", what.word()])
            .stdin(Stdio::null())
            .stdout(Stdio::piped());
        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(error) => {
                // Without the tool, niri's own screenshot still works.
                tracing::error!("{TOOL} not started: {error}; niri's screenshot instead");
                if self.niri_screenshot() {
                    return Ok(());
                }
                return Err(t!(
                    "{tool} did not start: {error}",
                    tool = TOOL,
                    error = error
                ));
            }
        };
        let Some(stdout) = child.stdout.take() else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(t!("No connection to the tool").into());
        };
        set_nonblocking(&stdout);
        let pid = child.id();
        let mut output = None;
        if let Some(handle) = self.capture.handle.clone() {
            // The source watches a copy of the descriptor; the pipe itself
            // stays with the tool's entry, so its end can drain it.
            match stdout.as_fd().try_clone_to_owned() {
                Ok(fd) => {
                    let source = Generic::new(fd, Interest::READ, Mode::Level);
                    match handle.insert_source(source, move |_, _, shell| {
                        Ok(if shell.tool_output(pid) {
                            PostAction::Remove
                        } else {
                            PostAction::Continue
                        })
                    }) {
                        Ok(token) => output = Some(token),
                        Err(error) => tracing::warn!("tool output not watched: {error}"),
                    }
                }
                Err(error) => tracing::warn!("tool output not watched: {error}"),
            }
            watch_exit(&handle, pid, move |shell| shell.tool_ended(pid));
        }
        self.capture.tools.push(Tool {
            child,
            stdout: Some(stdout),
            line: Vec::new(),
            answered: false,
            output,
        });
        Ok(())
    }

    /// Read what tool `pid` wrote; true once its line is complete or the
    /// pipe ended.
    fn tool_output(&mut self, pid: u32) -> bool {
        let Some(tool) = self.capture.tool(pid) else {
            return true;
        };
        let ended = tool.read();
        if ended {
            // The source goes with the `Remove` returned below.
            tool.output = None;
            tool.stdout = None;
            self.tool_answer(pid);
        }
        ended
    }

    /// Tool `pid`'s line is in: act on it once.
    fn tool_answer(&mut self, pid: u32) {
        let Some(tool) = self.capture.tool(pid).filter(|t| !t.answered) else {
            return;
        };
        tool.answered = true;
        let text = String::from_utf8_lossy(&tool.line);
        let line = text.lines().next().unwrap_or("");
        let outcome = Outcome::parse(line).unwrap_or_else(|| {
            tracing::warn!(line, "the screenshot tool gave no result");
            Outcome::Failed(t!("The tool gave no answer").into())
        });
        self.outcome(outcome);
    }

    /// Tool `pid` ended: after its answer (and the clipboard), or crashed
    /// before it.
    fn tool_ended(&mut self, pid: u32) {
        let Some(tool) = self.capture.tool(pid) else {
            return;
        };
        let status = tool.child.wait();
        // A line written just before the end may still sit in the pipe.
        tool.read();
        tool.stdout = None;
        if !status.as_ref().is_ok_and(|s| s.success()) {
            tracing::warn!(?status, "the screenshot tool ended");
        }
        self.tool_answer(pid);
        if let Some(index) = self.capture.tools.iter().position(|t| t.child.id() == pid) {
            let tool = self.capture.tools.swap_remove(index);
            self.capture.forget(tool.output);
        }
    }

    fn outcome(&mut self, outcome: Outcome) {
        let Some(qh) = self.capture.qh.clone() else {
            return;
        };
        match outcome {
            Outcome::Cancelled | Outcome::Shared(_) => {}
            Outcome::Failed(error) => {
                self.shell_notice(&qh, (t!("Screenshot failed"), &error));
            }
            Outcome::Copied {
                what,
                width,
                height,
            } => {
                let size = format!("{} · {width} × {height}", what.label());
                self.shell_notice(&qh, (t!("Copied to the clipboard"), &size));
            }
            Outcome::Photo {
                what,
                width,
                height,
                clipboard,
                path,
            } => {
                let body = photo_body(clipboard, &path);
                let app = format!("{} · {width} × {height}", what.label());
                let text = (app.as_str(), t!("Screenshot taken"), body.as_str());
                self.file_notice(&qh, text, path, true);
            }
            Outcome::Video {
                what,
                output,
                region,
                audio,
            } => self.start_recording(
                &qh,
                Job {
                    what,
                    output,
                    region,
                    audio,
                    encoder: Encoder::detect(),
                },
            ),
        }
    }

    fn start_recording(&mut self, qh: &QueueHandle<NiwoeShell>, job: Job) {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default();
        let Some(stamp) = screenshot::Stamp::now() else {
            self.shell_notice(
                qh,
                (
                    t!("Recording not started"),
                    t!("The time could not be read."),
                ),
            );
            return;
        };
        let path = screenshot::expand(screenshot::VIDEO_PATTERN, stamp, &home);
        if let Some(dir) = path.parent() {
            if let Err(error) = std::fs::create_dir_all(dir) {
                let body = format!("{}: {error}", dir.display());
                self.shell_notice(qh, (t!("Recording not started"), &body));
                return;
            }
        }
        let mut command = Command::new(screenshot::RECORDER);
        command
            .args(screenshot::recorder_args(
                job.what,
                &job.output,
                job.region,
                job.audio,
                job.encoder,
                &path,
            ))
            .stdin(Stdio::null())
            .stdout(Stdio::null());
        // SAFETY: prctl is async-signal-safe; a shell that dies ends the
        // recording cleanly instead of leaving it running.
        unsafe {
            command.pre_exec(|| {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGINT);
                Ok(())
            });
        }
        let child = match command.spawn() {
            Ok(child) => child,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                self.shell_notice(
                    qh,
                    (
                        t!("wf-recorder is not installed"),
                        t!("Screen recordings need the package wf-recorder."),
                    ),
                );
                return;
            }
            Err(error) => {
                let body = format!("wf-recorder: {error}");
                self.shell_notice(qh, (t!("Recording not started"), &body));
                return;
            }
        };
        tracing::info!(path = %path.display(), audio = job.audio, encoder = ?job.encoder, "screen recording started");
        let started = Instant::now();
        let mut timer_token = None;
        if let Some(handle) = self.capture.handle.clone() {
            watch_exit(&handle, child.id(), |shell| shell.recording_ended());
            let timer = Timer::from_deadline(started + SECOND);
            match handle.insert_source(timer, |deadline, _, shell| {
                shell.draw_panel_for_recording();
                TimeoutAction::ToInstant(deadline + SECOND)
            }) {
                Ok(token) => timer_token = Some(token),
                Err(error) => tracing::warn!("recording timer not started: {error}"),
            }
        }
        self.capture.recording = Some(Recording {
            child,
            job,
            path,
            started,
            stopping: false,
            stopped: None,
            timer: timer_token,
        });
        self.draw_panel(qh, RepaintReason::Ipc);
    }

    fn no_video(&mut self, qh: &QueueHandle<NiwoeShell>, title: &str) {
        let body = t!("wf-recorder ended without writing a video. Details are in the shell's log.");
        self.shell_notice(qh, (title, body));
    }

    fn draw_panel_for_recording(&mut self) {
        if let Some(qh) = self.capture.qh.clone() {
            self.draw_panel(&qh, RepaintReason::Clock);
        }
    }

    fn recording_ended(&mut self) {
        let Some(mut recording) = self.capture.recording.take() else {
            return;
        };
        let status = recording.child.wait();
        self.capture.forget(recording.timer.take());
        let Some(qh) = self.capture.qh.clone() else {
            return;
        };
        self.draw_panel(&qh, RepaintReason::Ipc);
        let written = std::fs::metadata(&recording.path).is_ok_and(|m| m.len() > 0);
        let quick = recording.started.elapsed() < QUICK_END && !recording.stopping;
        let ok = status.as_ref().is_ok_and(|s| s.success()) || recording.stopping;
        if written && ok && !quick {
            tracing::info!(path = %recording.path.display(), "screen recording saved");
            let end = recording.stopped.unwrap_or_else(Instant::now);
            let seconds = end.saturating_duration_since(recording.started).as_secs();
            let app = format!("Video · {}:{:02}", seconds / 60, seconds % 60);
            let body = home_relative(&recording.path);
            let text = (app.as_str(), t!("Screen recording saved"), body.as_str());
            self.file_notice(&qh, text, recording.path.clone(), false);
        } else if recording.job.encoder == Encoder::Nvidia
            && !recording.stopping
            && recording.started.elapsed() < ENCODER_TRIAL
        {
            tracing::warn!(?status, "NVENC did not start, the processor encodes");
            let _ = std::fs::remove_file(&recording.path);
            let encoder = Encoder::Processor;
            self.start_recording(
                &qh,
                Job {
                    encoder,
                    ..recording.job
                },
            );
        } else {
            tracing::warn!(?status, written, "screen recording failed");
            self.no_video(&qh, t!("Recording failed"));
        }
    }
}

/// The notice text of a saved photo: the clipboard, then where it is.
fn photo_body(clipboard: bool, path: &std::path::Path) -> String {
    let place = home_relative(path);
    if clipboard {
        format!("{}\n{place}", t!("Copied to the clipboard"))
    } else {
        place
    }
}

/// `path` with the home folder as `~`.
fn home_relative(path: &std::path::Path) -> String {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    match home
        .as_deref()
        .and_then(|home| path.strip_prefix(home).ok())
    {
        Some(rest) if !rest.as_os_str().is_empty() => format!("~/{}", rest.display()),
        _ => path.display().to_string(),
    }
}

fn set_nonblocking(stdout: &ChildStdout) {
    let fd = stdout.as_raw_fd();
    // SAFETY: flag changes on a descriptor we own.
    unsafe {
        let flags = libc::fcntl(fd, libc::F_GETFL);
        if flags >= 0 {
            libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK);
        }
    }
}

/// Call `ended` once process `pid` has ended (pidfd, no polling).
fn watch_exit(
    handle: &LoopHandle<'static, NiwoeShell>,
    pid: u32,
    ended: impl FnOnce(&mut NiwoeShell) + 'static,
) {
    // SAFETY: pidfd_open on our own child.
    let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid as libc::pid_t, 0) };
    if fd < 0 {
        tracing::warn!("no pidfd for {pid}: {}", std::io::Error::last_os_error());
        return;
    }
    // SAFETY: pidfd_open just returned this descriptor; we own it.
    let fd = unsafe { OwnedFd::from_raw_fd(fd as i32) };
    let watched = handle.insert_source(Generic::new(fd, Interest::READ, Mode::Level), {
        let mut ended = Some(ended);
        move |_, _, shell| {
            if let Some(ended) = ended.take() {
                ended(shell);
            }
            Ok(PostAction::Remove)
        }
    });
    if let Err(error) = watched {
        tracing::warn!("process {pid} not watched: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_photo_notice_says_where_it_went() {
        let path = std::path::Path::new("/nirgends/Bilder/x.png");
        assert_eq!(
            photo_body(true, path),
            "In die Zwischenablage kopiert\n/nirgends/Bilder/x.png"
        );
        assert_eq!(photo_body(false, path), "/nirgends/Bilder/x.png");
        if let Some(home) = std::env::var_os("HOME").filter(|h| h.len() > 1) {
            let inside = PathBuf::from(home).join("Bilder/x.png");
            assert_eq!(home_relative(&inside), "~/Bilder/x.png");
        }
    }

    #[test]
    fn the_tool_line_is_read_from_a_nonblocking_pipe() {
        let mut child = Command::new("sh")
            .args([
                "-c",
                "printf 'photo area 10 20 1 /tmp/a b.png\\n'; sleep 0.2",
            ])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let stdout = child.stdout.take().unwrap();
        set_nonblocking(&stdout);
        let mut tool = Tool {
            child,
            stdout: Some(stdout),
            line: Vec::new(),
            answered: false,
            output: None,
        };
        let started = Instant::now();
        while !tool.read() {
            assert!(started.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(5));
        }
        let text = String::from_utf8(tool.line.clone()).unwrap();
        assert_eq!(
            Outcome::parse(text.lines().next().unwrap()),
            Some(Outcome::Photo {
                what: Start::Area,
                width: 10,
                height: 20,
                clipboard: true,
                path: PathBuf::from("/tmp/a b.png"),
            })
        );
        let _ = tool.child.wait();
    }
}
