//! GTK's desktop settings in GIO's keyfile backend.
//!
//! With `GSETTINGS_BACKEND=keyfile` GIO keeps all settings in one file,
//! `~/.config/glib-2.0/settings/keyfile`, with a group per schema path and
//! values in GVariant text form. GIO watches the file, so running GTK
//! programs and the settings portal follow a change at once. Programs in
//! the session may store their own settings there too; only NIWOE's keys
//! in [`GROUP`] are replaced, everything else stays.

use std::fs;
use std::path::{Path, PathBuf};

use niwoe_config::ThemeConfig;

use super::palette::{accent_name, app_icon_theme};
use super::Cursor;

pub(super) const GROUP: &str = "org/gnome/desktop/interface";

// GNOME's own switch, `high-contrast` in org.gnome.desktop.a11y.interface,
// stays untouched on purpose: with it GTK 3 leaves NIWOE's theme for its
// built-in one, which is white in dark mode too. The contrast reaches
// programs through the exported colours.

/// The font of the terminal and of the text editor; the text size of the
/// settings reaches them through `text-scaling-factor`.
const MONOSPACE: &str = "DejaVu Sans Mono 11";

pub(super) fn keyfile_path(config_home: &Path) -> PathBuf {
    config_home
        .join("glib-2.0")
        .join("settings")
        .join("keyfile")
}

/// The value of `key` in `[group]`, without its quotes.
pub(super) fn value<'a>(text: &'a str, group: &str, key: &str) -> Option<&'a str> {
    let header = format!("[{group}]");
    text.lines()
        .map(str::trim)
        .skip_while(|line| *line != header)
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .filter_map(|line| line.split_once('='))
        .find(|(known, _)| known.trim() == key)
        .map(|(_, value)| value.trim().trim_matches('\''))
}

/// The GTK theme programs have loaded now; empty before the first time.
pub(super) fn gtk_theme(config_home: &Path) -> String {
    let text = fs::read_to_string(keyfile_path(config_home)).unwrap_or_default();
    value(&text, GROUP, "gtk-theme").unwrap_or_default().into()
}

/// `gtk` is the name of the GTK theme to use.
pub(super) fn write(config_home: &Path, theme: &ThemeConfig, gtk: &str, cursor: Cursor) {
    let path = keyfile_path(config_home);
    let existing = fs::read_to_string(&path).unwrap_or_default();
    let text = merge(&existing, GROUP, &entries(theme, gtk, cursor));
    let text = merge(&text, WINDOWS, &window_entries());
    super::write_file(&path, &text);
}

/// Of the programs that draw their own window bar.
const WINDOWS: &str = "org/gnome/desktop/wm/preferences";

/// The buttons every window of ours has; GNOME alone shows only the last.
pub(super) fn window_entries() -> Vec<(&'static str, String)> {
    vec![("button-layout", quote("appmenu:minimize,maximize,close"))]
}

/// NIWOE's keys in [`GROUP`], values already in GVariant text form.
pub(super) fn entries(
    theme: &ThemeConfig,
    gtk: &str,
    cursor: Cursor,
) -> Vec<(&'static str, String)> {
    let scheme = if theme.appearance_is_light() {
        "prefer-light"
    } else {
        "prefer-dark"
    };
    vec![
        ("gtk-theme", quote(gtk)),
        ("icon-theme", quote(&app_icon_theme(theme))),
        ("font-name", quote(&theme.fonts.ui)),
        ("monospace-font-name", quote(MONOSPACE)),
        ("cursor-theme", quote(cursor.theme)),
        ("cursor-size", cursor.size.to_string()),
        ("color-scheme", quote(scheme)),
        ("text-scaling-factor", text_factor(theme.fonts.text_percent)),
        ("accent-color", quote(accent_name(theme.colors.accent))),
    ]
}

/// A GVariant double: it needs its point ("1.0", "1.25").
fn text_factor(percent: u32) -> String {
    format!("{:?}", f64::from(percent) / 100.0)
}

/// A GVariant string literal.
fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'"))
}

/// `existing` with the keys of `entries` set in `[group]`. Other groups,
/// other keys and comments stay as they are.
pub(super) fn merge(existing: &str, group: &str, entries: &[(&str, String)]) -> String {
    let header = format!("[{group}]");
    let ours = |line: &str| {
        line.split_once('=')
            .is_some_and(|(key, _)| entries.iter().any(|(k, _)| *k == key.trim()))
    };
    let mut out = String::with_capacity(existing.len() + 256);
    let mut in_group = false;
    let mut placed = false;
    for line in existing.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_group = trimmed == header;
            out.push_str(line);
            out.push('\n');
            if in_group && !placed {
                push_entries(&mut out, entries);
                placed = true;
            }
            continue;
        }
        if in_group && ours(trimmed) {
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    if !placed {
        if !out.is_empty() && !out.ends_with("\n\n") {
            out.push('\n');
        }
        out.push_str(&header);
        out.push('\n');
        push_entries(&mut out, entries);
    }
    out
}

fn push_entries(out: &mut String, entries: &[(&str, String)]) {
    for (key, value) in entries {
        out.push_str(key);
        out.push('=');
        out.push_str(value);
        out.push('\n');
    }
}
