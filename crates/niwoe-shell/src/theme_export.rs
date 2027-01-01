//! Hand the NIWOE look to GTK and Qt programs. Everything comes from the
//! active theme (`niwoe-tokens` / `niwoe-config`); no third-party theme.
//!
//! What goes where:
//! - GSettings `org.gnome.desktop.interface` (GTK theme, icons, font, cursor,
//!   dark or light, accent) in GIO's keyfile backend. The NIWOE session sets
//!   `GSETTINGS_BACKEND=keyfile` (see [`crate::session_env`]), so only
//!   programs in this session read it. Other desktops keep their dconf.
//! - GTK3 and plain GTK4: the themes `Yaru-NIWOE-Dark` and `…-Light` in
//!   `~/.local/share/themes`, GTK's built-in theme recoloured. Each has a
//!   second name, so that new colours reach running programs (`gtk.rs`).
//! - The signs on window buttons: our own, laid over the icon theme
//!   (`signs.rs`).
//! - libadwaita: colour variables for both modes in
//!   `~/.config/gtk-4.0/gtk.css`. That file is shared with every desktop, so
//!   NIWOE writes it only while it is missing or NIWOE's own; a file the
//!   user wrote stays untouched.
//! - Qt5 and Qt6: settings and a colour scheme for qt5ct and qt6ct. Qt reads
//!   them only with `QT_QPA_PLATFORMTHEME=qt6ct`, which the session sets.
//! - KDE programs: `kdeglobals` in `~/.config/niwoe/toolkit`, which the
//!   session puts first in `XDG_CONFIG_DIRS`.
//! - Ptyxis: a palette with both sides, named in its profile (`terminal.rs`).
//! - GNOME's text editor: a scheme for each look (`editor.rs`).
//! - Zed: a theme with both sides and presets (`zed.rs`).
//!
//! Written at start, on a mode switch and when the cursor changes. GTK and
//! libadwaita programs follow at once (GIO watches the keyfile, see
//! `gtk.rs`); Qt programs on their next start.

mod editor;
mod gsettings;
mod gtk;
mod kde;
mod palette;
mod qt;
mod signs;
mod terminal;
#[cfg(test)]
mod tests;
mod zed;

use std::fs;
use std::path::{Path, PathBuf};

use niwoe_config::{Access, ThemeConfig, ThemeManager};
use niwoe_tokens::Look;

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
    /// `active`, which is `look`, and its counterpart; that falls back to
    /// `active` when it cannot be loaded.
    fn around(active: &ThemeConfig, look: Look) -> Self {
        let other = like(active)(look.other_side()).unwrap_or_else(|| active.clone());
        let (dark, light) = match look.light {
            true => (other, active.clone()),
            false => (active.clone(), other),
        };
        Self { dark, light }
    }
}

/// Any look with the contrast and text size of `active`.
fn like(active: &ThemeConfig) -> impl FnMut(Look) -> Option<ThemeConfig> {
    let mut themes = ThemeManager::new().for_access(Access {
        high_contrast: niwoe_tokens::Palette::from(&active.colors).is_high_contrast(),
        text_percent: active.fonts.text_percent,
    });
    move |look| {
        let name = look.name();
        match themes.set_theme(&name) {
            Ok(()) => Some(themes.current().config.clone()),
            Err(e) => {
                tracing::warn!("theme_export: theme {name} not loaded: {e}");
                None
            }
        }
    }
}

/// Write every toolkit file for `theme`. Problems are logged.
pub(crate) fn export_theme(theme: &ThemeConfig, look: Look, cursor: Cursor) {
    let (Some(config), Some(data)) = (config_home(), data_home()) else {
        tracing::warn!("theme_export: no home folder; GTK and Qt keep their defaults");
        return;
    };
    let in_use = gsettings::gtk_theme(&config);
    let modes = Modes::around(theme, look);
    signs::write(&data, &modes);
    let names = gtk::write(&config, &data, &modes, &in_use);
    let gtk = if look.light { names.light } else { names.dark };
    gsettings::write(&config, theme, gtk, cursor);
    terminal::write(&config, &data, &modes);
    editor::write(&config, &data, look, like(theme));
    zed::write(&config, theme, &modes);
    qt::write(&config, theme);
    kde::write(&toolkit_dir(&config), theme);
    tracing::info!(
        "theme_export: GTK and Qt files written (light={})",
        theme.appearance_is_light()
    );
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
