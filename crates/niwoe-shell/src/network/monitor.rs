//! Follows `nmcli monitor`, so the shell re-reads the network state only
//! when NetworkManager reports a change.

use std::io::{BufRead, BufReader};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::Duration;

/// Pause before restarting a monitor that exited.
const RESTART_DELAY: Duration = Duration::from_secs(30);

/// Run the monitor on its own thread and call `on_change` for every line it
/// prints. A missing nmcli stops the thread; a monitor that dies restarts.
pub(crate) fn spawn(on_change: impl Fn() + Send + 'static) {
    let started = std::thread::Builder::new()
        .name("nmcli-monitor".into())
        .spawn(move || loop {
            let mut command = Command::new("nmcli");
            command
                .arg("monitor")
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null());
            // SAFETY: prctl is async-signal-safe; it only ties the monitor's
            // life to the shell so it never outlives a crash.
            unsafe {
                command.pre_exec(|| {
                    libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                    Ok(())
                });
            }
            let mut child = match command.spawn() {
                Ok(child) => child,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    tracing::warn!("nmcli not found; network status stays as read at start");
                    return;
                }
                Err(error) => {
                    tracing::warn!("nmcli monitor failed to start: {error}");
                    std::thread::sleep(RESTART_DELAY);
                    continue;
                }
            };
            if let Some(stdout) = child.stdout.take() {
                for _ in BufReader::new(stdout).lines().map_while(Result::ok) {
                    on_change();
                }
            }
            let status = child.wait();
            tracing::warn!("nmcli monitor ended ({status:?}); restarting");
            std::thread::sleep(RESTART_DELAY);
        });
    if let Err(error) = started {
        tracing::warn!("nmcli monitor thread not started: {error}");
    }
}
