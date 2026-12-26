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
    /// Files with the program of this desktop id.
    With(String, Vec<PathBuf>),
    Terminal(PathBuf),
}

impl Start {
    pub fn run(self, token: Option<&str>) {
        match self {
            Start::Files(paths) => files(&paths, token),
            Start::Window(dir) => window(&dir, token),
            Start::With(id, paths) => with(&id, &paths, token),
            Start::Terminal(dir) => terminal(&dir, token),
        }
    }
}

/// Each file with the default program for its type, found as "Öffnen mit"
/// finds it. `xdg-open` asks `file`, which has other names for source code
/// and none for an empty text; it is left with what has no program here.
fn files(paths: &[PathBuf], token: Option<&str>) {
    let dirs = niwoe_mime::XdgDirs::from_env().with_desktop("niwoe");
    let db = niwoe_mime::MimeDb::load(&dirs);
    let index = niwoe_mime::DesktopIndex::load(&dirs);
    let assoc = niwoe_mime::Associations::load(&dirs);
    for path in paths.iter().take(MOST) {
        let mime = db.type_of_path(path);
        let found = assoc.default_with_parents(&mime, &db, &index);
        let one = std::slice::from_ref(path);
        if found.is_some_and(|(id, _)| start(&index, &id, one, token)) {
            continue;
        }
        let mut command = Command::new("xdg-open");
        command.arg(path);
        detached(command, token);
    }
}

fn with(id: &str, paths: &[PathBuf], token: Option<&str>) {
    let dirs = niwoe_mime::XdgDirs::from_env().with_desktop("niwoe");
    let index = niwoe_mime::DesktopIndex::load(&dirs);
    let id = format!("{}.desktop", id.strip_suffix(".desktop").unwrap_or(id));
    start(&index, &id, paths, token);
}

/// Files with the program of this entry. False: it cannot be started.
fn start(
    index: &niwoe_mime::DesktopIndex,
    id: &str,
    paths: &[PathBuf],
    token: Option<&str>,
) -> bool {
    let Some(commands) = niwoe_folder::launch::commands(index, id, paths) else {
        return false;
    };
    for command in commands {
        detached(command, token);
    }
    true
}

fn terminal(dir: &Path, token: Option<&str>) {
    let mut command = Command::new(niwoe_folder::launch::terminal());
    command.current_dir(dir);
    detached(command, token);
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
