//! Environment variables for programs in the NIWOE session, so GTK and Qt
//! read the files that [`crate::theme_export`] writes:
//!
//! - `GSETTINGS_BACKEND=keyfile`: GTK's desktop settings come from NIWOE's
//!   keyfile instead of dconf, which other desktops share.
//! - `QT_QPA_PLATFORMTHEME=qt6ct`: Qt5 and Qt6 take palette, icons and font
//!   from qt5ct and qt6ct.
//! - `XDG_CONFIG_DIRS` starts with NIWOE's toolkit folder, where KDE
//!   programs find `kdeglobals`. A user's own `~/.config/kdeglobals` wins.
//! - `XDG_CURRENT_DESKTOP` names NIWOE and niri: gio reads NIWOE's defaults
//!   (`niwoe-mimeapps.list`; niri has none), the portal frontend takes
//!   `niri-portals.conf` under niri and `niwoe-portals.conf` under NIWOE's
//!   own compositor. Decision of the user (file dialog, way a).
//! - `GTK_USE_PORTAL=1`: GTK 3 programs use the portal's file dialog
//!   (NIWOE's) instead of their own.
//!
//! They reach programs three ways: niri passes them to everything it starts
//! (`generated/environment.kdl`), D-Bus to the services it starts (the
//! settings portal), and the shell sets them on what it starts itself.

use std::fmt::Write as _;
use std::path::Path;
use std::sync::OnceLock;

use niwoe_niri::config::kdl_string;

/// The cursor niri hands to what it starts, kept for what the shell starts
/// itself: the shell's own environment holds the cursor from when it was
/// started, which is stale after a change in the settings.
static CURSOR: std::sync::Mutex<Option<(String, u32)>> = std::sync::Mutex::new(None);

/// Remember the cursor just written for niri.
pub(crate) fn set_cursor(theme: &str, size: u32) {
    if let Ok(mut cursor) = CURSOR.lock() {
        *cursor = Some((theme.to_string(), size));
    }
}

/// `XCURSOR_THEME` and `XCURSOR_SIZE` for a program the shell starts.
pub(crate) fn cursor_vars() -> Vec<(&'static str, String)> {
    let cursor = CURSOR.lock().ok().and_then(|cursor| cursor.clone());
    match cursor {
        Some((theme, size)) if !theme.is_empty() => {
            vec![("XCURSOR_THEME", theme), ("XCURSOR_SIZE", size.to_string())]
        }
        _ => Vec::new(),
    }
}

#[cfg(test)]
thread_local! {
    /// Tests must not depend on the session they are run in.
    static ON_NIWOE_NOW: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether this session runs on NIWOE's own compositor, not on niri.
pub(crate) fn on_niwoe() -> bool {
    #[cfg(test)]
    return ON_NIWOE_NOW.get();
    #[cfg(not(test))]
    niwoe_niri::socket_path().is_ok_and(|path| niwoe_niri::is_niwoe(&path))
}

/// Run `body` as under NIWOE's own compositor, on this thread only.
#[cfg(test)]
pub(crate) fn with_niwoe<T>(body: impl FnOnce() -> T) -> T {
    let before = ON_NIWOE_NOW.replace(true);
    let result = body();
    ON_NIWOE_NOW.set(before);
    result
}

/// What the session calls itself. The first name with a portal
/// configuration decides: niri has its own portals, NIWOE's own compositor
/// has others.
const ON_NIWOE: &str = "NIWOE:niri";
const ON_NIRI: &str = "niri:NIWOE";

pub(crate) fn desktop() -> &'static str {
    if crate::session_env::on_niwoe() {
        ON_NIWOE
    } else {
        ON_NIRI
    }
}

/// The variables, worked out once per shell start.
pub(crate) fn vars() -> &'static [(&'static str, String)] {
    static VARS: OnceLock<Vec<(&'static str, String)>> = OnceLock::new();
    VARS.get_or_init(|| {
        let dirs = std::env::var("XDG_CONFIG_DIRS").ok();
        let home = crate::theme_export::config_home();
        compute(dirs.as_deref(), home.as_deref())
    })
}

fn compute(config_dirs: Option<&str>, config_home: Option<&Path>) -> Vec<(&'static str, String)> {
    let mut vars = vec![
        ("GSETTINGS_BACKEND", "keyfile".to_string()),
        ("QT_QPA_PLATFORMTHEME", "qt6ct".to_string()),
        ("XDG_CURRENT_DESKTOP", desktop().to_string()),
        ("GTK_USE_PORTAL", "1".to_string()),
    ];
    if let Some(home) = config_home {
        let toolkit = crate::theme_export::toolkit_dir(home);
        let toolkit = toolkit.to_string_lossy();
        // The shell may inherit a value that already starts with the folder.
        let rest = config_dirs.filter(|d| !d.is_empty()).unwrap_or("/etc/xdg");
        let mut dirs = vec![toolkit.as_ref()];
        dirs.extend(
            rest.split(':')
                .filter(|d| !d.is_empty() && *d != toolkit.as_ref()),
        );
        vars.push(("XDG_CONFIG_DIRS", dirs.join(":")));
    }
    vars
}

/// The `environment` section niri includes from `generated/environment.kdl`.
pub(crate) fn niri_kdl(vars: &[(&str, String)]) -> String {
    let mut out = String::from(
        "// Written by NIWOE for GTK and Qt. Changes here are overwritten.\nenvironment {\n",
    );
    for (key, value) in vars {
        let _ = writeln!(out, "    {key} {}", kdl_string(value));
    }
    out.push_str("}\n");
    out
}

/// `KEY=value` arguments for `dbus-update-activation-environment`.
pub(crate) fn assignments<'a>(vars: &'a [(&'a str, String)]) -> impl Iterator<Item = String> + 'a {
    vars.iter().map(|(key, value)| format!("{key}={value}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_vars_follow_the_last_written_cursor() {
        set_cursor("breeze_cursors", 32);
        assert_eq!(
            cursor_vars(),
            [
                ("XCURSOR_THEME", "breeze_cursors".to_string()),
                ("XCURSOR_SIZE", "32".to_string())
            ]
        );
    }

    #[test]
    fn toolkit_folder_comes_first_once() {
        let home = Path::new("/home/a/.config");
        let vars = compute(Some("/home/a/.config/niwoe/toolkit:/etc/xdg"), Some(home));
        let dirs = &vars
            .iter()
            .find(|(k, _)| *k == "XDG_CONFIG_DIRS")
            .unwrap()
            .1;
        assert_eq!(dirs, "/home/a/.config/niwoe/toolkit:/etc/xdg");

        let vars = compute(None, Some(home));
        let dirs = &vars
            .iter()
            .find(|(k, _)| *k == "XDG_CONFIG_DIRS")
            .unwrap()
            .1;
        assert_eq!(dirs, "/home/a/.config/niwoe/toolkit:/etc/xdg");
    }

    #[test]
    fn each_session_finds_its_own_portals() {
        assert!(desktop().starts_with("niri"));
        assert!(with_niwoe(desktop).starts_with("NIWOE"));
    }

    #[test]
    fn niri_section_and_dbus_arguments() {
        let vars = compute(None, None);
        let kdl = niri_kdl(&vars);
        assert!(kdl.contains("environment {\n    GSETTINGS_BACKEND \"keyfile\"\n"));
        assert!(kdl.contains("    QT_QPA_PLATFORMTHEME \"qt6ct\"\n"));
        assert!(kdl.contains("    XDG_CURRENT_DESKTOP \"niri:NIWOE\"\n"));
        let args: Vec<_> = assignments(&vars).collect();
        assert_eq!(
            args,
            [
                "GSETTINGS_BACKEND=keyfile",
                "QT_QPA_PLATFORMTHEME=qt6ct",
                "XDG_CURRENT_DESKTOP=niri:NIWOE",
                "GTK_USE_PORTAL=1"
            ]
        );
    }
}
