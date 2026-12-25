//! Starting programs: files with the program for their type, and further
//! windows. They keep running when this window closes.

use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// More files than this are not opened at once.
const MOST: usize = 12;

pub fn files(paths: &[PathBuf]) {
    for path in paths.iter().take(MOST) {
        let mut command = Command::new("xdg-open");
        command.arg(path);
        detached(command);
    }
}

/// Another window of the file manager at `dir`.
pub fn window(dir: &Path) {
    let program = std::env::current_exe().unwrap_or_else(|_| "niwoe-files".into());
    let mut command = Command::new(program);
    command.arg(dir);
    detached(command);
}

fn detached(mut command: Command) {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0);
    match command.spawn() {
        // Waited for on a thread, so nothing is left behind as a zombie.
        Ok(mut child) => {
            let wait = std::thread::Builder::new().name("wait".into());
            let _ = wait.spawn(move || child.wait());
        }
        Err(e) => tracing::warn!("{:?}: {e}", command.get_program()),
    }
}
