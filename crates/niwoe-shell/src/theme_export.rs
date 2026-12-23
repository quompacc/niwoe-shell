//! Hand the NIWOE look to GTK and Qt programs. Everything comes from the
//! active theme (`niwoe-tokens` / `niwoe-config`); no third-party theme.
//!
//! What goes where:
//! - GSettings `org.gnome.desktop.interface` (GTK theme, icons, font, cursor,
//!   dark or light, accent) in GIO's keyfile backend. The NIWOE session sets
//!   `GSETTINGS_BACKEND=keyfile` (see [`crate::session_env`]), so only
//!   programs in this session read it. Other desktops keep their dconf.
//! - GTK3 and plain GTK4: the themes `NIWOE-Dark` and `NIWOE-Light` in
//!   `~/.local/share/themes`, GTK's built-in theme recoloured.
//! - libadwaita: colour variables for both modes in
//!   `~/.config/gtk-4.0/gtk.css`. That file is shared with every desktop, so
//!   NIWOE writes it only while it is missing or NIWOE's own; a file the
//!   user wrote stays untouched.
//! - Qt5 and Qt6: settings and a colour scheme for qt5ct and qt6ct. Qt reads
//!   them only with `QT_QPA_PLATFORMTHEME=qt6ct`, which the session sets.
//! - KDE programs: `kdeglobals` in `~/.config/niwoe/toolkit`, which the
//!   session puts first in `XDG_CONFIG_DIRS`.
//! - kitty: `~/.config/kitty/niwoe-theme.conf` for the active mode; running
//!   kitty windows reload it at once (`kitty.rs`).
//!
//! Written at start, on a mode switch and when the cursor changes. GTK and
//! libadwaita programs follow at once (GIO watches the keyfile, see
//! `gtk.rs`); Qt programs on their next start.

mod gsettings;
mod gtk;
mod kde;
mod kitty;
mod palette;
mod qt;
#[cfg(test)]
mod tests;

use std::fs;
use std::path::{Path, PathBuf};

use niwoe_config::{Access, ThemeConfig, ThemeManager};

/// The cursor the user chose; it lives outside the theme.
#[derive(Clone, Copy)]
pub(crate) struct Cursor<'a> {
    pub(crate) theme: &'a str,
    pub(crate) size: u32,
}

/// Both modes; GTK gets both, so a switch needs no new files.
pub(super) struct Modes {
    pub(super) dark: ThemeConfig,
    pub(super) light: ThemeConfig,
}

impl Modes {
    /// The installed dark and light themes, with `active` for its own mode.
    /// A mode that cannot be loaded falls back to `active`.
    fn around(active: &ThemeConfig) -> Self {
        let load = |name: &str| {
            // The other mode gets the same contrast and text size.
            let high_contrast = niwoe_tokens::Palette::from(&active.colors).is_high_contrast();
            let mut themes = ThemeManager::new().for_access(Access {
                high_contrast,
                text_percent: active.fonts.text_percent,
            });
            match themes.set_theme(name) {
                Ok(()) => Some(themes.current().config.clone()),
                Err(e) => {
                    tracing::warn!("theme_export: theme {name} not loaded: {e}");
                    None
                }
            }
        };
        if active.appearance_is_light() {
            Self {
                dark: load("dark").unwrap_or_else(|| active.clone()),
                light: active.clone(),
            }
        } else {
            Self {
                dark: active.clone(),
                light: load("light").unwrap_or_else(|| active.clone()),
            }
        }
    }
}

/// Write every toolkit file for `theme`. Problems are logged.
pub(crate) fn export_theme(theme: &ThemeConfig, cursor: Cursor) {
    let (Some(config), Some(data)) = (config_home(), data_home()) else {
        tracing::warn!("theme_export: no home folder; GTK and Qt keep their defaults");
        return;
    };
    gtk::write(&config, &data, &Modes::around(theme));
    gsettings::write(&config, theme, cursor);
    qt::write(&config, theme);
    kde::write(&toolkit_dir(&config), theme);
    tracing::info!(
        "theme_export: GTK and Qt files written (light={})",
        theme.appearance_is_light()
    );
}

/// Write the terminal's colours and glass. The glass cover follows the
/// wallpaper (`backdrop`, where the cards measured it), so this runs on a
/// mode switch and whenever the cover changes.
pub(crate) fn export_terminal(theme: &ThemeConfig, backdrop: niwoe_tokens::Backdrop) {
    let Some(config) = config_home() else {
        return;
    };
    kitty::write(&config, theme, backdrop);
}

/// NIWOE's own folder for toolkit files that only the session points to.
pub(crate) fn toolkit_dir(config_home: &Path) -> PathBuf {
    config_home.join("niwoe").join("toolkit")
}

/// `~/.config` from `XDG_CONFIG_HOME` (must be absolute) or `HOME`.
pub(crate) fn config_home() -> Option<PathBuf> {
    abs_env("XDG_CONFIG_HOME").or_else(|| home().map(|h| h.join(".config")))
}

/// `~/.local/share` from `XDG_DATA_HOME` (must be absolute) or `HOME`.
fn data_home() -> Option<PathBuf> {
    abs_env("XDG_DATA_HOME").or_else(|| home().map(|h| h.join(".local").join("share")))
}

fn abs_env(key: &str) -> Option<PathBuf> {
    std::env::var_os(key)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

/// Replace `path` with `contents` through a temporary file and a rename, so
/// a program watching it never reads half a file. Before the first time
/// NIWOE replaces a file it did not write, a copy is kept as `<path>.bak`.
fn write_file(path: &Path, contents: &str) {
    if fs::read_to_string(path).is_ok_and(|old| old == contents) {
        return;
    }
    backup_user_file(path);
    if let Err(e) = niwoe_config::atomic_file::write_atomic(
        path,
        contents.as_bytes(),
        niwoe_config::atomic_file::MODE_SHARED,
    ) {
        tracing::warn!("theme_export: write {:?}: {}", path, e);
    }
}

/// Write a file that other desktops read too: only while it is missing or
/// NIWOE's own, never over the user's file.
fn write_if_ours(path: &Path, contents: &str) {
    match fs::read_to_string(path) {
        Ok(existing) if !is_niwoe_generated(&existing) => {
            tracing::info!("theme_export: {:?} is the user's own, left as it is", path);
        }
        _ => write_file(path, contents),
    }
}

fn backup_user_file(path: &Path) {
    let Ok(existing) = fs::read_to_string(path) else {
        return;
    };
    if is_niwoe_generated(&existing) {
        return;
    }
    let mut backup = path.as_os_str().to_owned();
    backup.push(".bak");
    let backup = PathBuf::from(backup);
    if backup.exists() {
        return;
    }
    match fs::copy(path, &backup) {
        Ok(_) => tracing::info!("theme_export: kept the user's {:?} as {:?}", path, backup),
        Err(e) => tracing::warn!("theme_export: backup {:?} -> {:?}: {}", path, backup, e),
    }
}

/// Files this module writes say so in their first lines.
fn is_niwoe_generated(contents: &str) -> bool {
    let head = contents.get(..512).unwrap_or(contents).to_ascii_lowercase();
    head.contains("generated") && head.contains("niwoe")
}
