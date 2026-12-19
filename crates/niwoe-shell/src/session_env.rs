//! Environment variables for programs in the NIWOE session, so GTK and Qt
//! read the files that [`crate::theme_export`] writes:
//!
//! - `GSETTINGS_BACKEND=keyfile`: GTK's desktop settings come from NIWOE's
//!   keyfile instead of dconf, which other desktops share.
//! - `QT_QPA_PLATFORMTHEME=qt6ct`: Qt5 and Qt6 take palette, icons and font
//!   from qt5ct and qt6ct.
//! - `XDG_CONFIG_DIRS` starts with NIWOE's toolkit folder, where KDE
//!   programs find `kdeglobals`. A user's own `~/.config/kdeglobals` wins.
//!
//! They reach programs three ways: niri passes them to everything it starts
//! (`generated/environment.kdl`), D-Bus to the services it starts (the
//! settings portal), and the shell sets them on what it starts itself.

use std::fmt::Write as _;
use std::path::Path;
use std::sync::OnceLock;

use niwoe_niri::config::kdl_string;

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
    fn niri_section_and_dbus_arguments() {
        let vars = compute(None, None);
        let kdl = niri_kdl(&vars);
        assert!(kdl.contains("environment {\n    GSETTINGS_BACKEND \"keyfile\"\n"));
        assert!(kdl.contains("    QT_QPA_PLATFORMTHEME \"qt6ct\"\n"));
        let args: Vec<_> = assignments(&vars).collect();
        assert_eq!(
            args,
            ["GSETTINGS_BACKEND=keyfile", "QT_QPA_PLATFORMTHEME=qt6ct"]
        );
    }
}
