use std::path::PathBuf;

use niwoe_app_catalog::{is_executable_available, launch_argv, DesktopEntry};

/// Under systemd the desktop is a target of the user's services: portals and
/// others wait for it, and end with it (`niwoe-session` stops it). The
/// compositor has already told them the screen.
fn start_session_target() {
    if !std::path::Path::new("/run/systemd/system").is_dir() {
        return;
    }
    let mut cmd = std::process::Command::new("systemctl");
    cmd.args(["--user", "start", "--no-block", "niwoe-session.target"]);
    crate::spawn::detached_logged(cmd, "niwoe-session.target");
}

/// Start the programs of the autostart folders.
pub fn launch_autostart_apps() {
    start_session_target();
    let dirs = autostart_dirs();
    let mut entries: Vec<(String, PathBuf)> = Vec::new();

    // Collect entries: user dir overrides system dir entries of the same filename
    for dir in &dirs {
        if let Ok(read) = std::fs::read_dir(dir) {
            for entry in read.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                    continue;
                }
                let name = path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                if !entries.iter().any(|(n, _)| n == &name) {
                    entries.push((name, path));
                }
            }
        }
    }

    let wayland_display = std::env::var("WAYLAND_DISPLAY").unwrap_or_default();
    let xdg_runtime = std::env::var("XDG_RUNTIME_DIR").unwrap_or_default();
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    // By this `niwoe-session` finds them again when the session ends.
    let session = std::env::var("NIWOE_SESSION").unwrap_or_default();

    for (name, path) in entries {
        match parse_desktop_file(&path, &desktop) {
            Some(spec) if !spec.disabled => {
                tracing::info!("autostart: launching {} ({})", name, spec.exec_argv[0]);
                let mut cmd = std::process::Command::new(&spec.exec_argv[0]);
                cmd.args(&spec.exec_argv[1..])
                    .env("WAYLAND_DISPLAY", &wayland_display)
                    .env("XDG_RUNTIME_DIR", &xdg_runtime)
                    .env("NIWOE_AUTOSTART", &session);
                if let Err(e) = crate::spawn::detached(cmd) {
                    tracing::warn!("autostart: failed to launch {}: {}", name, e);
                }
            }
            Some(_) => {
                tracing::debug!(
                    "autostart: skipping {} (hidden, desktop excluded or TryExec missing)",
                    name
                );
            }
            None => {
                tracing::debug!("autostart: skipping {} (no Exec or not Application)", name);
            }
        }
    }
}

struct DesktopSpec {
    exec_argv: Vec<String>,
    disabled: bool,
}

fn parse_desktop_file(path: &std::path::Path, desktop: &str) -> Option<DesktopSpec> {
    let content = std::fs::read_to_string(path).ok()?;
    parse_desktop_entry(&content, desktop, path.to_str())
}

/// The Desktop Entry rules are those of `niwoe_app_catalog::DesktopEntry`;
/// `location` fills `%k`.
fn parse_desktop_entry(
    content: &str,
    desktop: &str,
    location: Option<&str>,
) -> Option<DesktopSpec> {
    let entry = DesktopEntry::parse(content);
    // Only launch Application entries
    if entry.get("Type") != Some("Application") {
        return None;
    }
    let argv = launch_argv(&entry.exec(location).ok()?);
    if argv.first().is_none_or(String::is_empty) {
        return None;
    }
    let try_exec_missing = entry
        .non_empty("TryExec")
        .is_some_and(|binary| !is_executable_available(binary));

    Some(DesktopSpec {
        exec_argv: argv,
        disabled: entry.is_true("Hidden")
            || try_exec_missing
            || !desktop_allowed(desktop, entry.get("OnlyShowIn"), entry.get("NotShowIn")),
    })
}

// XDG_CURRENT_DESKTOP is colon-separated; desktop entry lists use semicolons.
// NoDisplay only controls menu visibility and must not disable autostart.
fn desktop_allowed(desktop: &str, only: Option<&str>, not: Option<&str>) -> bool {
    let matches = |list: &str| {
        desktop
            .split(':')
            .filter(|name| !name.is_empty())
            .any(|name| list.split(';').any(|entry| entry == name))
    };
    only.is_none_or(matches) && !not.is_some_and(matches)
}

fn autostart_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    // User-level first (higher priority)
    if let Ok(config) = std::env::var("XDG_CONFIG_HOME") {
        dirs.push(PathBuf::from(config).join("autostart"));
    } else if let Ok(home) = std::env::var("HOME") {
        dirs.push(PathBuf::from(home).join(".config/autostart"));
    }
    // System-level
    let system_dirs = std::env::var("XDG_CONFIG_DIRS").unwrap_or_else(|_| "/etc/xdg".to_string());
    for d in system_dirs.split(':') {
        if !d.is_empty() {
            dirs.push(PathBuf::from(d).join("autostart"));
        }
    }
    dirs
}

#[cfg(test)]
mod tests {
    use super::parse_desktop_entry;

    fn enabled(keys: &str, desktop: &str) -> bool {
        let content = format!("[Desktop Entry]\nType=Application\nExec=example --flag\n{keys}");
        let spec = parse_desktop_entry(&content, desktop, None).expect("application entry");
        assert_eq!(spec.exec_argv, ["example", "--flag"]);
        !spec.disabled
    }

    #[test]
    fn excludes_foreign_desktop_autostarts() {
        assert!(!enabled("OnlyShowIn=KDE;GNOME;", "NIWOE"));
        assert!(enabled("OnlyShowIn=KDE;NIWOE;", "NIWOE"));
        assert!(!enabled("NotShowIn=NIWOE;", "NIWOE"));
        assert!(enabled("NotShowIn=KDE;", "NIWOE"));
    }

    #[test]
    fn matches_exact_names_in_desktop_lists() {
        assert!(enabled("OnlyShowIn=NIWOE;", "Other:NIWOE"));
        assert!(!enabled("NotShowIn=NIWOE;", "Other:NIWOE"));
        assert!(!enabled("OnlyShowIn=NIWOE;", "NiwoeExtra"));
        assert!(!enabled("OnlyShowIn=NIWOE;", "niwoe"));
        assert!(!enabled("OnlyShowIn=;", ":"));
        assert!(!enabled("OnlyShowIn=NIWOE;", ""));
        assert!(enabled("", ""));
    }

    #[test]
    fn hidden_disables_but_no_display_does_not() {
        assert!(enabled("NoDisplay=true\n", "NIWOE"));
        assert!(!enabled("Hidden=true\nNoDisplay=false\n", "NIWOE"));
        assert!(!enabled("NoDisplay=true\nHidden=true\n", "NIWOE"));
    }

    #[test]
    fn a_missing_try_exec_disables_the_entry() {
        assert!(!enabled("TryExec=/definitely/missing/niwoe\n", "NIWOE"));
        assert!(enabled("TryExec=/bin/sh\n", "NIWOE"));
    }

    #[test]
    fn the_first_exec_wins_and_keys_may_have_spaces() {
        let spec = parse_desktop_entry(
            "[Desktop Entry]\nType = Application\nExec = first \"a b\" %U\nExec=second\n",
            "",
            None,
        )
        .expect("application entry");
        assert_eq!(spec.exec_argv, ["first", "a b"]);
        assert!(!spec.disabled);
    }

    #[test]
    fn an_invalid_exec_is_not_launched() {
        assert!(parse_desktop_entry(
            "[Desktop Entry]\nType=Application\nExec=app \"open\n",
            "",
            None
        )
        .is_none());
    }

    #[test]
    fn ignores_keys_in_other_groups() {
        assert!(enabled(
            "[Desktop Action other]\nOnlyShowIn=KDE;\nHidden=true",
            "NIWOE"
        ));
    }
}
