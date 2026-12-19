//! Default applications from the XDG `mimeapps.list` files, read and
//! written directly; used only by the one-shot worker.
//!
//! Outside the big desktops `xdg-mime` does nothing else, and it is not
//! installed everywhere. Lookup order follows the XDG MIME Applications
//! spec: desktop-specific files before plain ones, config before data.
use std::path::{Path, PathBuf};

pub(super) trait Backend {
    fn query(&mut self, mime: &str) -> Result<Option<String>, ()>;
    fn set(&mut self, desktop_id: &str, mimes: &[&str]) -> bool;
}

const SECTION: &str = "[Default Applications]";

pub(super) struct MimeApps {
    /// Files in lookup order; the first that names a default wins.
    search: Vec<PathBuf>,
    /// The user's own file, the only one written.
    user: PathBuf,
}

impl MimeApps {
    pub(super) fn new() -> Self {
        let env = |key: &str| std::env::var_os(key).filter(|value| !value.is_empty());
        let home = env("HOME").map(PathBuf::from).unwrap_or_default();
        let config_home = env("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".config"));
        let data_home = env("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".local/share"));
        let split = |key: &str, fallback: &str| -> Vec<PathBuf> {
            std::env::split_paths(&env(key).unwrap_or_else(|| fallback.into())).collect()
        };
        let desktops: Vec<String> = env("XDG_CURRENT_DESKTOP")
            .map(|value| {
                value
                    .to_string_lossy()
                    .split(':')
                    .filter(|name| !name.is_empty())
                    .map(str::to_lowercase)
                    .collect()
            })
            .unwrap_or_default();
        let mut config_dirs = vec![config_home.clone()];
        config_dirs.extend(split("XDG_CONFIG_DIRS", "/etc/xdg"));
        let mut data_dirs = vec![data_home];
        data_dirs.extend(split("XDG_DATA_DIRS", "/usr/local/share:/usr/share"));
        let data_dirs: Vec<PathBuf> = data_dirs.iter().map(|d| d.join("applications")).collect();
        let mut search = Vec::new();
        for dir in config_dirs.iter().chain(&data_dirs) {
            for desktop in &desktops {
                search.push(dir.join(format!("{desktop}-mimeapps.list")));
            }
            search.push(dir.join("mimeapps.list"));
        }
        Self {
            search,
            user: config_home.join("mimeapps.list"),
        }
    }
}

impl Backend for MimeApps {
    fn query(&mut self, mime: &str) -> Result<Option<String>, ()> {
        for path in &self.search {
            match std::fs::read_to_string(path) {
                Ok(text) => {
                    if let Some(id) = default_in(&text, mime) {
                        return Ok(Some(id));
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => return Err(()),
            }
        }
        Ok(None)
    }

    fn set(&mut self, desktop_id: &str, mimes: &[&str]) -> bool {
        let text = match std::fs::read_to_string(&self.user) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(_) => return false,
        };
        write_atomic(&self.user, &with_defaults(&text, desktop_id, mimes)).is_ok()
    }
}

/// The first usable entry of `mime` in the `[Default Applications]` group.
fn default_in(text: &str, mime: &str) -> Option<String> {
    let mut in_section = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_section = line == SECTION;
            continue;
        }
        if !in_section {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key.trim() != mime {
            continue;
        }
        return value
            .split(';')
            .map(str::trim)
            .find(|id| id.ends_with(".desktop") && !id.chars().any(char::is_control))
            .map(str::to_owned);
    }
    None
}

/// `text` with every one of `mimes` set to `desktop_id` alone; other lines
/// and groups stay as they were.
fn with_defaults(text: &str, desktop_id: &str, mimes: &[&str]) -> String {
    let mut out = String::with_capacity(text.len() + mimes.len() * 48);
    let mut in_section = false;
    let mut written = false;
    let entries = || {
        mimes
            .iter()
            .map(|mime| format!("{mime}={desktop_id};\n"))
            .collect::<String>()
    };
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            if in_section && !written {
                out.push_str(&entries());
                written = true;
            }
            in_section = trimmed == SECTION;
        } else if in_section {
            let key = trimmed.split_once('=').map(|(key, _)| key.trim());
            if key.is_some_and(|key| mimes.contains(&key)) {
                continue;
            }
        }
        out.push_str(line);
        out.push('\n');
    }
    if in_section && !written {
        out.push_str(&entries());
        written = true;
    }
    if !written {
        if !out.is_empty() && !out.ends_with("\n\n") {
            out.push('\n');
        }
        out.push_str(SECTION);
        out.push('\n');
        out.push_str(&entries());
    }
    out
}

fn write_atomic(path: &Path, content: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let partial = path.with_extension("list.partial");
    std::fs::write(&partial, content)?;
    std::fs::rename(&partial, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_the_default_group() {
        let text = "[Added Associations]\ntext/html=a.desktop;\n\n\
                    [Default Applications]\ntext/html=b.desktop;c.desktop;\n";
        assert_eq!(default_in(text, "text/html").as_deref(), Some("b.desktop"));
        assert_eq!(default_in(text, "image/png"), None);
    }

    #[test]
    fn skips_entries_that_are_not_desktop_files() {
        let text = "[Default Applications]\ntext/plain= ;x;editor.desktop\n";
        assert_eq!(
            default_in(text, "text/plain").as_deref(),
            Some("editor.desktop")
        );
    }

    #[test]
    fn writing_replaces_entries_and_keeps_the_rest() {
        let text = "# mine\n[Default Applications]\ntext/html=old.desktop;\n\
                    image/png=viewer.desktop;\n[Added Associations]\nx/y=z.desktop;\n";
        let out = with_defaults(text, "new.desktop", &["text/html", "application/xhtml+xml"]);
        assert_eq!(
            out,
            "# mine\n[Default Applications]\nimage/png=viewer.desktop;\n\
             text/html=new.desktop;\napplication/xhtml+xml=new.desktop;\n\
             [Added Associations]\nx/y=z.desktop;\n"
        );
        assert_eq!(
            default_in(&out, "text/html").as_deref(),
            Some("new.desktop")
        );
    }

    #[test]
    fn writing_adds_the_group_when_missing() {
        assert_eq!(
            with_defaults("", "a.desktop", &["text/plain"]),
            "[Default Applications]\ntext/plain=a.desktop;\n"
        );
        assert_eq!(
            with_defaults("[Added Associations]\nx/y=z.desktop;\n", "a.desktop", &["text/plain"]),
            "[Added Associations]\nx/y=z.desktop;\n\n[Default Applications]\ntext/plain=a.desktop;\n"
        );
    }
}
