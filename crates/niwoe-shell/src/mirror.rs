//! The main monitor's picture on the others. niri cannot mirror; `wl-mirror`
//! copies the picture into a window that fills the other monitor. The shell
//! owns one per monitor: they end with it (PR_SET_PDEATHSIG), and one that
//! ends by itself is started again unless it keeps ending at once.

use std::os::unix::io::{FromRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use smithay_client_toolkit::reexports::calloop::{
    generic::Generic, Interest, LoopHandle, Mode, PostAction, RegistrationToken,
};

use crate::wayland::NiwoeShell;

/// The program, also the name of its Void package.
pub(crate) const PROGRAM: &str = "wl-mirror";
pub(crate) const APP_ID: &str = "at.yrlf.wl_mirror";
const TITLE: &str = "niwoe-mirror ";
/// One that ends sooner than this after its start counts as failing.
const QUICK: Duration = Duration::from_secs(10);
const MAX_QUICK_EXITS: u32 = 3;

/// The title of the window that fills `output`.
pub(crate) fn title(output: &str) -> String {
    format!("{TITLE}{output}")
}

/// The monitor this window shows the picture on; `None` for all others.
pub(crate) fn shows_on(window: &niwoe_niri::Window) -> Option<&str> {
    let ours = window.app_id.as_deref() == Some(APP_ID);
    window
        .title
        .as_deref()?
        .strip_prefix(TITLE)
        .filter(|_| ours)
}

/// Whether the program is there.
pub(crate) fn possible() -> bool {
    if crate::session_env::on_niwoe() {
        return false;
    }
    crate::settings_view::program_on_path(PROGRAM)
}

struct Mirror {
    main: String,
    output: String,
    child: Child,
    token: Option<RegistrationToken>,
    started: Instant,
}

#[derive(Default)]
pub(crate) struct Mirrors {
    handle: Option<LoopHandle<'static, NiwoeShell>>,
    /// The monitor to copy and those that show it.
    wanted: (String, Vec<String>),
    running: Vec<Mirror>,
    quick_exits: u32,
}

impl Mirrors {
    /// Give it the event loop; before that nothing is started.
    pub(crate) fn install(&mut self, handle: LoopHandle<'static, NiwoeShell>) {
        self.handle = Some(handle);
        self.run();
    }

    /// Show `main` on `outputs`, and on no other.
    pub(crate) fn set(&mut self, main: &str, outputs: &[String]) {
        if self.wanted.0 == main && self.wanted.1 == outputs {
            return;
        }
        self.wanted = (main.into(), outputs.into());
        self.quick_exits = 0;
        self.run();
    }

    fn run(&mut self) {
        let Some(handle) = self.handle.clone() else {
            return;
        };
        let (main, outputs) = &self.wanted;
        self.running.retain_mut(|mirror| {
            let stays = mirror.main == *main && outputs.contains(&mirror.output);
            if !stays {
                mirror.stop(&handle);
            }
            stays
        });
        for output in outputs {
            if self.running.iter().any(|mirror| mirror.output == *output) {
                continue;
            }
            match start(&handle, main, output) {
                Ok(mirror) => self.running.push(mirror),
                Err(error) => tracing::warn!("{PROGRAM} not started: {error}"),
            }
        }
    }

    /// The one with this process ended by itself.
    fn exited(&mut self, pid: u32) {
        let Some(at) = self.running.iter().position(|m| m.child.id() == pid) else {
            return;
        };
        let mut mirror = self.running.remove(at);
        let status = mirror.child.wait();
        let quick = mirror.started.elapsed() < QUICK;
        self.quick_exits = if quick { self.quick_exits + 1 } else { 0 };
        if self.quick_exits >= MAX_QUICK_EXITS {
            tracing::error!(?status, "{PROGRAM} keeps ending; not starting it again");
            return;
        }
        tracing::warn!(?status, output = %mirror.output, "{PROGRAM} ended; starting it again");
        self.run();
    }
}

impl Drop for Mirrors {
    fn drop(&mut self) {
        if let Some(handle) = &self.handle {
            for mirror in &mut self.running {
                mirror.stop(handle);
            }
        }
    }
}

impl Mirror {
    fn stop(&mut self, handle: &LoopHandle<'static, NiwoeShell>) {
        if let Some(token) = self.token.take() {
            handle.remove(token);
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn start(
    handle: &LoopHandle<'static, NiwoeShell>,
    main: &str,
    output: &str,
) -> std::io::Result<Mirror> {
    let mut command = Command::new(PROGRAM);
    command
        .args(["--fullscreen", "--title", &title(output), main])
        .stdin(Stdio::null());
    // SAFETY: prctl is async-signal-safe; it only ties the program's life
    // to the shell's.
    unsafe {
        command.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
            Ok(())
        });
    }
    let child = command.spawn()?;
    tracing::info!(main, output, pid = child.id(), "mirroring");
    let token = watch(handle, child.id());
    Ok(Mirror {
        main: main.into(),
        output: output.into(),
        child,
        token,
        started: Instant::now(),
    })
}

/// Register a pidfd for `pid`: readable once the process has ended.
fn watch(handle: &LoopHandle<'static, NiwoeShell>, pid: u32) -> Option<RegistrationToken> {
    // SAFETY: a plain system call; what it returns is checked.
    let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid as libc::pid_t, 0) };
    if fd < 0 {
        let error = std::io::Error::last_os_error();
        tracing::warn!("no pidfd for {PROGRAM}: {error}; it is not restarted if it ends");
        return None;
    }
    // SAFETY: pidfd_open just returned this descriptor; we own it.
    let fd = unsafe { OwnedFd::from_raw_fd(fd as i32) };
    let source = Generic::new(fd, Interest::READ, Mode::Level);
    handle
        .insert_source(source, move |_, _, shell| {
            shell.mirrors.exited(pid);
            Ok(PostAction::Remove)
        })
        .inspect_err(|error| tracing::warn!("{PROGRAM} not watched: {error}"))
        .ok()
}
