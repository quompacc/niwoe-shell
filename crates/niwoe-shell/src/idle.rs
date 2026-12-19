//! Screen blanking after idle time, through swayidle (UEBERGABE §5:
//! "vorerst swayidle").
//!
//! swayidle waits on niri's idle notification and runs
//! `niri msg action power-off-monitors` when the time is up; niri powers
//! the monitors on again at the next input by itself. The shell owns the
//! one swayidle process: a new timeout replaces it, "off" stops it, and
//! PR_SET_PDEATHSIG ends it with the shell, so a restarted shell never
//! finds a second one running.

use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};

#[derive(Default)]
pub(crate) struct Idle {
    child: Option<Child>,
}

impl Idle {
    /// Blank after `secs`, or never with `None`.
    pub(crate) fn set(&mut self, secs: Option<u64>) {
        self.stop();
        let Some(secs) = secs.filter(|&s| s > 0) else {
            tracing::info!("idle blanking off");
            return;
        };
        let mut command = Command::new("swayidle");
        command
            .args(arguments(secs))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        // SAFETY: prctl is async-signal-safe; it only ties swayidle's life
        // to the shell's.
        unsafe {
            command.pre_exec(|| {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                Ok(())
            });
        }
        match command.spawn() {
            Ok(child) => {
                tracing::info!("idle blanking after {secs} s (swayidle {})", child.id());
                self.child = Some(child);
            }
            Err(error) => tracing::warn!("swayidle not started: {error}"),
        }
    }

    fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for Idle {
    fn drop(&mut self) {
        self.stop();
    }
}

fn arguments(secs: u64) -> Vec<String> {
    vec![
        "-w".into(),
        "timeout".into(),
        secs.to_string(),
        "niri msg action power-off-monitors".into(),
    ]
}

#[cfg(test)]
mod tests {
    #[test]
    fn swayidle_gets_one_timeout_that_powers_off_the_monitors() {
        assert_eq!(
            super::arguments(300),
            ["-w", "timeout", "300", "niri msg action power-off-monitors"]
        );
    }
}
