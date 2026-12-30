//! Starting programs: files with the program for their type, and further
//! windows. They keep running when this window closes.

use std::path::{Path, PathBuf};
use std::process::Command;

use niwoe_client::launch;
use niwoe_client::start::run;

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
            Start::Files(paths) => all(launch::opening(&paths), token),
            Start::Window(dir) => window(&dir, token),
            Start::With(id, paths) => with(&id, &paths, token),
            Start::Terminal(dir) => terminal(&dir, token),
        }
    }
}

fn all(commands: Vec<Command>, token: Option<&str>) {
    for command in commands {
        run(command, token);
    }
}

fn with(id: &str, paths: &[PathBuf], token: Option<&str>) {
    let dirs = niwoe_mime::XdgDirs::from_env().with_desktop("niwoe");
    let index = niwoe_mime::DesktopIndex::load(&dirs);
    let id = format!("{}.desktop", id.strip_suffix(".desktop").unwrap_or(id));
    all(
        launch::commands(&index, &id, paths).unwrap_or_default(),
        token,
    );
}

fn terminal(dir: &Path, token: Option<&str>) {
    let mut command = Command::new(launch::terminal());
    command.current_dir(dir);
    run(command, token);
}

fn window(dir: &Path, token: Option<&str>) {
    let program = niwoe_sys::own::program("niwoe-files");
    let mut command = Command::new(program);
    command.arg(dir);
    run(command, token);
}
