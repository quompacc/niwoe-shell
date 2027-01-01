//! Screen blanking after idle time and locking before sleep, through
//! swayidle (UEBERGABE §5: "vorerst swayidle").
//!
//! swayidle waits on niri's idle notification and runs
//! `niri msg action power-off-monitors` when the time is up (after locking
//! the session, if the user wants that); niri powers the monitors on again
//! at the next input by itself. It also locks the session before sleep and
//! on logind's Lock signal, so it runs even with blanking off. `-w` makes it
//! wait for `niwoe-lock -f`, which returns once the session is locked, so
//! logind does not suspend an unlocked session.
//!
//! The shell owns the one swayidle process: new settings replace it, and
//! PR_SET_PDEATHSIG ends it with the shell, so a restarted shell never finds
//! a second one running. A pidfd in the event loop tells the shell when
//! swayidle ends by itself; it is reaped and started again, unless it keeps
//! ending right after its start.

use std::os::unix::io::{FromRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use smithay_client_toolkit::reexports::calloop::{
    generic::Generic, Interest, LoopHandle, Mode, PostAction, RegistrationToken,
};

use niwoe_i18n::t;

use crate::wayland::NiwoeShell;

/// Locks the session; returns once it is locked (or refused, or after a
/// few seconds at most).
const LOCK: &str = "niwoe-lock -f";
const BLANK: &str = "niri msg action power-off-monitors";
/// Before sleep: once locked, no program draws any more until the computer is
/// back. NVIDIA's driver would leave some of them hanging. Under niri both do
/// nothing.
const REST: &str = "niwoe-lock -f; niwoe-compositor rest";
const WAKE: &str = "niwoe-compositor wake";
/// A swayidle that ends sooner than this after its start counts as failing.
const QUICK: Duration = Duration::from_secs(10);
/// Quick ends in a row after which swayidle is not started again.
const MAX_QUICK_EXITS: u32 = 3;

/// Asks logind like the menu does, but gives way to whatever keeps the
/// computer awake, such as a running update.
const SUSPEND: &str = "systemctl suspend --check-inhibitors=yes";

/// What happens without input, and after how many seconds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Settings {
    pub(crate) blank_after: Option<u64>,
    pub(crate) lock_on_idle: bool,
    pub(crate) suspend_after: Option<u64>,
}

struct Running {
    child: Child,
    token: Option<RegistrationToken>,
    started: Instant,
}

#[derive(Default)]
pub(crate) struct Idle {
    handle: Option<LoopHandle<'static, NiwoeShell>>,
    settings: Option<Settings>,
    running: Option<Running>,
    quick_exits: u32,
}

impl Idle {
    /// Give it the event loop, so it notices when swayidle ends.
    pub(crate) fn install(&mut self, handle: LoopHandle<'static, NiwoeShell>) {
        self.handle = Some(handle);
    }

    /// (Re)starts swayidle with these settings.
    pub(crate) fn set(&mut self, settings: Settings) {
        self.settings = Some(settings);
        self.quick_exits = 0;
        self.start();
    }

    fn start(&mut self) {
        self.stop();
        let Some(settings) = self.settings else {
            return;
        };
        let mut command = Command::new("swayidle");
        // stdout and stderr stay the shell's: niwoe-lock started by swayidle
        // logs there.
        command.args(arguments(settings)).stdin(Stdio::null());
        // SAFETY: prctl is async-signal-safe; it only ties swayidle's life
        // to the shell's.
        unsafe {
            command.pre_exec(|| {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                Ok(())
            });
        }
        let child = match command.spawn() {
            Ok(child) => child,
            Err(error) => {
                tracing::warn!("swayidle not started: {error}");
                return;
            }
        };
        match settings.blank_after {
            Some(secs) => tracing::info!(
                "idle blanking after {secs} s, lock on idle {} (swayidle {})",
                settings.lock_on_idle,
                child.id()
            ),
            None => tracing::info!(
                "idle blanking off; swayidle {} locks before sleep",
                child.id()
            ),
        }
        let token = self.watch(child.id());
        self.running = Some(Running {
            child,
            token,
            started: Instant::now(),
        });
    }

    /// Register a pidfd for `pid`: readable once the process has ended.
    fn watch(&self, pid: u32) -> Option<RegistrationToken> {
        let handle = self.handle.as_ref()?;
        let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid as libc::pid_t, 0) };
        if fd < 0 {
            tracing::warn!(
                "no pidfd for swayidle: {}; it is not restarted if it ends",
                std::io::Error::last_os_error()
            );
            return None;
        }
        // Safety: pidfd_open just returned this descriptor; we own it.
        let fd = unsafe { OwnedFd::from_raw_fd(fd as i32) };
        let source = Generic::new(fd, Interest::READ, Mode::Level);
        handle
            .insert_source(source, move |_, _, shell| {
                if !shell.power.idle.exited(pid) {
                    shell.idle_gave_up();
                }
                Ok(PostAction::Remove)
            })
            .inspect_err(|error| tracing::warn!("swayidle not watched: {error}"))
            .ok()
    }

    /// swayidle `pid` ended by itself: reap it and start it again. False
    /// when that is of no use any more.
    fn exited(&mut self, pid: u32) -> bool {
        let Some(running) = self.running.as_mut().filter(|r| r.child.id() == pid) else {
            return true;
        };
        let status = running.child.wait();
        let quick = running.started.elapsed() < QUICK;
        // The source removes itself after this call.
        self.running = None;
        self.quick_exits = if quick { self.quick_exits + 1 } else { 0 };
        if self.quick_exits >= MAX_QUICK_EXITS {
            tracing::error!(
                ?status,
                "swayidle keeps ending right after its start; not starting it again"
            );
            return false;
        }
        tracing::warn!(?status, "swayidle ended; starting it again");
        self.start();
        true
    }

    fn stop(&mut self) {
        if let Some(mut running) = self.running.take() {
            if let (Some(token), Some(handle)) = (running.token, self.handle.as_ref()) {
                handle.remove(token);
            }
            let _ = running.child.kill();
            let _ = running.child.wait();
        }
    }
}

impl NiwoeShell {
    /// Nobody would notice before the computer stands open.
    fn idle_gave_up(&mut self) {
        let Some(qh) = self.capture.qh.clone() else {
            return;
        };
        let title = t!("The screen does not lock by itself");
        let body = t!("swayidle keeps ending. Lock by hand until the next login: Super + L.");
        self.shell_notice(&qh, (title, body));
    }
}

impl Drop for Idle {
    fn drop(&mut self) {
        self.stop();
    }
}

fn arguments(settings: Settings) -> Vec<String> {
    let mut args = vec!["-w".to_string()];
    if let Some(secs) = settings.blank_after {
        let on_idle = if settings.lock_on_idle {
            format!("{LOCK}; {BLANK}")
        } else {
            BLANK.to_string()
        };
        args.extend(["timeout".into(), secs.to_string(), on_idle]);
    }
    if let Some(secs) = settings.suspend_after {
        args.extend(["timeout".into(), secs.to_string(), SUSPEND.into()]);
    }
    args.extend([
        "before-sleep".into(),
        REST.into(),
        "after-resume".into(),
        WAKE.into(),
        "lock".into(),
        LOCK.into(),
    ]);
    args
}

#[cfg(test)]
mod tests {
    use super::Settings;

    fn arguments(blank_after: Option<u64>, lock_on_idle: bool) -> Vec<String> {
        super::arguments(Settings {
            blank_after,
            lock_on_idle,
            suspend_after: None,
        })
    }

    #[test]
    fn it_suspends_after_its_own_time_and_locks_before() {
        let args = super::arguments(Settings {
            blank_after: None,
            lock_on_idle: false,
            suspend_after: Some(1800),
        });
        assert_eq!(args[1..3], ["timeout", "1800"]);
        assert!(args[3].starts_with("systemctl suspend"));
        assert_eq!(args[4..6], ["before-sleep", super::REST]);
    }

    #[test]
    fn idle_locks_then_powers_off_the_monitors() {
        assert_eq!(
            arguments(Some(300), true),
            [
                "-w",
                "timeout",
                "300",
                "niwoe-lock -f; niri msg action power-off-monitors",
                "before-sleep",
                super::REST,
                "after-resume",
                super::WAKE,
                "lock",
                "niwoe-lock -f"
            ]
        );
    }

    #[test]
    fn without_lock_on_idle_it_only_powers_off() {
        assert_eq!(
            arguments(Some(60), false)[1..4],
            ["timeout", "60", "niri msg action power-off-monitors"]
        );
    }

    #[test]
    fn with_blanking_off_it_still_locks_before_sleep() {
        assert_eq!(
            arguments(None, true),
            [
                "-w",
                "before-sleep",
                super::REST,
                "after-resume",
                super::WAKE,
                "lock",
                "niwoe-lock -f"
            ]
        );
    }
}
