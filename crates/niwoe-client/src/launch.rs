//! The commands that open files with an installed program.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use niwoe_app_catalog::{DesktopEntry, ExecArg};

use niwoe_mime::uri;

/// More files than this are not opened at once.
const MOST: usize = 12;

/// Each file with the default program for its type, found as "Öffnen mit"
/// finds it. `xdg-open` asks `file`, which has other names for source code
/// and none for an empty text; it is left with what has no program here.
pub fn opening(paths: &[PathBuf]) -> Vec<Command> {
    let dirs = niwoe_mime::XdgDirs::from_env().with_desktop("niwoe");
    let db = niwoe_mime::MimeDb::load(&dirs);
    let index = niwoe_mime::DesktopIndex::load(&dirs);
    let assoc = niwoe_mime::Associations::load(&dirs);
    let one = |path: &PathBuf| {
        let mime = db.type_of_path(path);
        let found = assoc.default_with_parents(&mime, &db, &index);
        let known = found.and_then(|(id, _)| commands(&index, &id, std::slice::from_ref(path)));
        known.unwrap_or_else(|| {
            let mut command = Command::new("xdg-open");
            command.arg(path);
            vec![command]
        })
    };
    paths.iter().take(MOST).flat_map(one).collect()
}

/// The entry's `Exec` with the files in the place it names. One that takes
/// a single file has a command for each. `None`: it cannot be started.
pub fn commands(
    index: &niwoe_mime::DesktopIndex,
    id: &str,
    paths: &[PathBuf],
) -> Option<Vec<Command>> {
    let Some(app) = index.get(id) else {
        tracing::warn!(id, "program not found");
        return None;
    };
    let raw = std::fs::read_to_string(&app.path).unwrap_or_default();
    let entry = DesktopEntry::parse(&raw);
    let args = match entry.exec(app.path.to_str()) {
        Ok(args) => args,
        Err(e) => {
            tracing::warn!(id, "program not started: {e}");
            return None;
        }
    };
    let mut out = Vec::new();
    for argv in filled(&args, paths) {
        let mut argv = argv.into_iter();
        let program = argv.next()?;
        let mut command = match entry.is_true("Terminal") {
            true => {
                let terminal = terminal();
                let mut command = Command::new(&terminal);
                command.args(terminal_args(&terminal)).arg(program);
                command
            }
            false => Command::new(program),
        };
        command.args(argv);
        if let Some(dir) = entry.non_empty("Path") {
            command.current_dir(dir);
        }
        out.push(command);
    }
    Some(out)
}

/// The argument vectors that open `paths`.
fn filled(args: &[ExecArg], paths: &[PathBuf]) -> Vec<Vec<OsString>> {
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

/// NIWOE's terminal.
pub const TERMINAL: &str = "ptyxis";

/// The user's terminal, else NIWOE's.
pub fn terminal() -> String {
    let own = std::env::var("TERMINAL").ok();
    own.filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| TERMINAL.into())
}

/// What `terminal` wants before the command to run in it.
pub fn terminal_args(terminal: &str) -> &'static [&'static str] {
    match is_ours(terminal) {
        true => &[NEW_WINDOW, "--"],
        false => &["-e"],
    }
}

/// Without it a running Ptyxis only comes to the front.
pub const NEW_WINDOW: &str = "--new-window";

/// Whether `program` is NIWOE's terminal.
pub fn is_ours(program: &str) -> bool {
    Path::new(program).file_name() == Some(TERMINAL.as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_reaches_the_terminal_in_its_own_way() {
        assert_eq!(terminal_args("/usr/bin/ptyxis"), [NEW_WINDOW, "--"]);
        assert_eq!(terminal_args("alacritty"), ["-e"]);
    }

    #[test]
    fn files_go_where_the_entry_names_them() {
        let args = |exec: &str| {
            DesktopEntry::parse(&format!("[Desktop Entry]\nExec={exec}\n"))
                .exec(None)
                .unwrap()
        };
        let paths = [PathBuf::from("/a b"), PathBuf::from("/c")];
        assert_eq!(
            filled(&args("x --new %U -z"), &paths),
            [["x", "--new", "file:///a%20b", "file:///c", "-z"]]
        );
        assert_eq!(filled(&args("x %f"), &paths), [["x", "/a b"], ["x", "/c"]]);
        assert_eq!(filled(&args("x"), &paths), [["x", "/a b"], ["x", "/c"]]);
    }
}
