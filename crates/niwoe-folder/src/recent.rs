//! The last folder per program, so the next dialog opens where the last
//! one ended: `$XDG_STATE_HOME/niwoe/dateidialog-ordner`, one line per
//! program ("app-id<TAB>path"), newest first, written atomically.

use std::path::{Path, PathBuf};

/// Programs remembered at most.
const KEEP: usize = 64;

/// Where the list lives.
pub fn file() -> Option<PathBuf> {
    let state = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))?;
    Some(state.join("niwoe/dateidialog-ordner"))
}

/// The folder `app` used last, if it still exists.
pub fn load(file: &Path, app: &str) -> Option<PathBuf> {
    let text = std::fs::read_to_string(file).ok()?;
    let dir = lines(&text)
        .find(|(id, _)| *id == app)
        .map(|(_, path)| PathBuf::from(path))?;
    (dir.is_absolute() && super::patient::is_dir(&dir) == Some(true)).then_some(dir)
}

/// Remember `dir` for `app`.
pub fn store(file: &Path, app: &str, dir: &Path) -> std::io::Result<()> {
    let Some(dir) = dir.to_str().filter(|d| !d.contains(['\t', '\n'])) else {
        return Ok(());
    };
    if app.contains(['\t', '\n']) {
        return Ok(());
    }
    let old = std::fs::read_to_string(file).unwrap_or_default();
    let mut text = format!("{app}\t{dir}\n");
    for (id, path) in lines(&old).filter(|(id, _)| *id != app).take(KEEP - 1) {
        text.push_str(id);
        text.push('\t');
        text.push_str(path);
        text.push('\n');
    }
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = file.with_extension("neu");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, file)
}

fn lines(text: &str) -> impl Iterator<Item = (&str, &str)> {
    text.lines().filter_map(|line| line.split_once('\t'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_folder_is_kept_per_program() {
        let dir = std::env::temp_dir().join(format!("niwoe-recent-{}", std::process::id()));
        let file = dir.join("state/dateidialog-ordner");
        let tmp = std::env::temp_dir();
        store(&file, "org.gnome.Papers", &tmp).unwrap();
        store(&file, "firefox", Path::new("/")).unwrap();
        store(&file, "org.gnome.Papers", Path::new("/")).unwrap();
        assert_eq!(load(&file, "org.gnome.Papers"), Some(PathBuf::from("/")));
        assert_eq!(load(&file, "firefox"), Some(PathBuf::from("/")));
        assert_eq!(load(&file, "unbekannt"), None);
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(text.lines().count(), 2);
        assert!(text.starts_with("org.gnome.Papers\t/"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
