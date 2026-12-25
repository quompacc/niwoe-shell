//! Starting programs: files with the program for their type, and further
//! windows. They keep running when this window closes.

use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use niwoe_sys::activation::TOKEN;

/// More files than this are not opened at once.
const MOST: usize = 12;

/// What waits for the compositor's leave to come to the front.
pub enum Start {
    Files(Vec<PathBuf>),
    /// Another window of the file manager at a folder.
    Window(PathBuf),
}

impl Start {
    pub fn run(self, token: Option<&str>) {
        match self {
            Start::Files(paths) => files(&paths, token),
            Start::Window(dir) => window(&dir, token),
        }
    }
}

fn files(paths: &[PathBuf], token: Option<&str>) {
    for path in paths.iter().take(MOST) {
        let mut command = Command::new("xdg-open");
        command.arg(path);
        detached(command, token);
    }
}

fn window(dir: &Path, token: Option<&str>) {
    let program = std::env::current_exe().unwrap_or_else(|_| "niwoe-files".into());
    let mut command = Command::new(program);
    command.arg(dir);
    detached(command, token);
}

fn detached(mut command: Command, token: Option<&str>) {
    // Ours was for this window only.
    match token {
        Some(token) => command.env(TOKEN, token),
        None => command.env_remove(TOKEN),
    };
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
