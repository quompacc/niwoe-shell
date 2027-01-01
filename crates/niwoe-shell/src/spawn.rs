//! Starting programs from the shell.
//!
//! Every program the shell starts (apps, the lock screen, autostart entries)
//! goes through [`detached`]. It double-forks like niri's own `spawn`: the
//! intermediate child starts a new session, forks the real program and exits
//! at once, so the shell reaps it immediately and the program is re-parented
//! to init. No zombies pile up, no thread waits per program, nothing polls,
//! and programs survive a restart of the shell.
//!
//! A global SIGCHLD reaper is deliberately avoided: it would also reap the
//! short-lived tools that [`crate::process::output_with_timeout`] waits for.

use std::{
    env, io,
    os::unix::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
};

/// Start `cmd` as a detached program. Returns once the intermediate child
/// has exited; the program itself keeps running on its own.
pub(crate) fn detached(mut cmd: Command) -> io::Result<()> {
    let program = cmd.get_program().to_string_lossy().into_owned();
    if !is_executable_available(&program) {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("{program}: program not found"),
        ));
    }
    cmd.stdin(Stdio::null());
    niwoe_sys::limits::usual_image(&mut cmd);
    cmd.envs(crate::session_env::vars().iter().map(|(k, v)| (*k, v)));
    cmd.envs(crate::session_env::cursor_vars());
    // SAFETY: the closure runs in the forked child before exec and only calls
    // async-signal-safe functions (fork, setsid, _exit).
    unsafe {
        cmd.pre_exec(|| match libc::fork() {
            -1 => Err(io::Error::last_os_error()),
            0 => {
                libc::setsid();
                Ok(())
            }
            _ => libc::_exit(0),
        });
    }
    let mut child = cmd.spawn()?;
    // The intermediate child exits right after its fork, so this returns at once.
    child.wait()?;
    Ok(())
}

/// Like [`detached`], logging the outcome instead of returning it.
pub(crate) fn detached_logged(cmd: Command, what: &str) -> bool {
    match detached(cmd) {
        Ok(()) => {
            tracing::info!("started {what}");
            true
        }
        Err(error) => {
            tracing::warn!("could not start {what}: {error}");
            false
        }
    }
}

/// True when `binary_or_path` names an executable file, directly or on `PATH`.
pub(crate) fn is_executable_available(binary_or_path: &str) -> bool {
    if binary_or_path.is_empty() {
        return false;
    }
    let candidate = Path::new(binary_or_path);
    if binary_or_path.contains('/') {
        return is_executable_file(candidate);
    }
    let Some(path) = env::var_os("PATH") else {
        return false;
    };
    env::split_paths(&path)
        .map(|entry| entry.join(binary_or_path))
        .any(|candidate| is_executable_file(&candidate))
}

fn is_executable_file(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata()
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

#[cfg(test)]
mod tests {
    use super::{detached, is_executable_available};
    use std::{
        process::Command,
        time::{Duration, Instant},
    };

    #[test]
    fn detached_program_runs_in_its_own_session() {
        let dir = std::env::temp_dir().join(format!("niwoe-spawn-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let marker = dir.join("sid");
        let mut cmd = Command::new("sh");
        cmd.arg("-c")
            .arg(format!("ps -o sid= -p $$ > {}", marker.display()));
        detached(cmd).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        let sid = loop {
            if let Ok(text) = std::fs::read_to_string(&marker) {
                if !text.trim().is_empty() {
                    break text.trim().parse::<i32>().unwrap();
                }
            }
            assert!(Instant::now() < deadline, "detached program did not run");
            std::thread::sleep(Duration::from_millis(20));
        };
        // A new session: its id differs from the test process's session.
        assert_ne!(sid, unsafe { libc::getsid(0) });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_program_is_reported_before_forking() {
        let error = detached(Command::new("definitely-not-a-real-binary-xyz")).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
        assert!(is_executable_available("sh"));
        assert!(!is_executable_available(""));
        assert!(!is_executable_available("/nonexistent/sh"));
    }
}
