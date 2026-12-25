//! Starting programs: files with the program for their type, and further
//! windows. They keep running when this window closes.

use std::ffi::OsString;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use niwoe_app_catalog::{DesktopEntry, ExecArg};
use niwoe_folder::uri;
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

fn files(paths: &[PathBuf], token: Option<&str>) {
    for path in paths.iter().take(MOST) {
        let mut command = Command::new("xdg-open");
        command.arg(path);
        detached(command, token);
    }
}

/// The entry's `Exec` with the files in the place it names. One that takes
/// a single file is started once for each.
fn with(id: &str, paths: &[PathBuf], token: Option<&str>) {
    let dirs = niwoe_mime::XdgDirs::from_env().with_desktop("niwoe");
    let index = niwoe_mime::DesktopIndex::load(&dirs);
    let id = format!("{}.desktop", id.strip_suffix(".desktop").unwrap_or(id));
    let Some(app) = index.get(&id) else {
        return tracing::warn!(id, "program not found");
    };
    let raw = std::fs::read_to_string(&app.path).unwrap_or_default();
    let entry = DesktopEntry::parse(&raw);
    let args = match entry.exec(app.path.to_str()) {
        Ok(args) => args,
        Err(e) => return tracing::warn!(id, "program not started: {e}"),
    };
    for argv in commands(&args, paths) {
        let mut argv = argv.into_iter();
        let Some(program) = argv.next() else { return };
        let mut command = match entry.is_true("Terminal") {
            true => {
                let mut command = Command::new(terminal_program());
                command.arg(program);
                command
            }
            false => Command::new(program),
        };
        command.args(argv);
        if let Some(dir) = entry.non_empty("Path") {
            command.current_dir(dir);
        }
        detached(command, token);
    }
}

/// The argument vectors that open `paths`.
fn commands(args: &[ExecArg], paths: &[PathBuf]) -> Vec<Vec<OsString>> {
    let fill = |paths: &[PathBuf]| {
        let mut out: Vec<OsString> = Vec::new();
        let mut taken = false;
        for arg in args {
            match arg {
                ExecArg::Literal(s) => out.push(s.into()),
                ExecArg::Files('u' | 'U') => {
                    out.extend(paths.iter().map(|p| uri::from_path(p).into()));
                    taken = true;
                }
                ExecArg::Files(_) => {
                    out.extend(paths.iter().map(OsString::from));
                    taken = true;
                }
            }
        }
        if !taken {
            out.extend(paths.iter().map(OsString::from));
        }
        out
    };
    let many = args.iter().any(|a| matches!(a, ExecArg::Files('F' | 'U')));
    match many {
        true => vec![fill(paths)],
        false => paths
            .iter()
            .take(MOST)
            .map(|p| fill(std::slice::from_ref(p)))
            .collect(),
    }
}

/// The user's terminal, else NIWOE's.
fn terminal_program() -> String {
    let own = std::env::var("TERMINAL").ok();
    own.filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| "kitty".into())
}

fn terminal(dir: &Path, token: Option<&str>) {
    let mut command = Command::new(terminal_program());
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_go_where_the_entry_names_them() {
        let args = |exec: &str| {
            DesktopEntry::parse(&format!("[Desktop Entry]\nExec={exec}\n"))
                .exec(None)
                .unwrap()
        };
        let paths = [PathBuf::from("/a b"), PathBuf::from("/c")];
        assert_eq!(
            commands(&args("x --new %U -z"), &paths),
            [["x", "--new", "file:///a%20b", "file:///c", "-z"]]
        );
        assert_eq!(
            commands(&args("x %f"), &paths),
            [["x", "/a b"], ["x", "/c"]]
        );
        assert_eq!(commands(&args("x"), &paths), [["x", "/a b"], ["x", "/c"]]);
    }
}
