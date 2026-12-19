//! Settings that niri applies, written as NIWOE's own niri config files.
//!
//! The shell renders a setting to KDL and hands it to one worker thread,
//! which validates and writes `generated/<name>.kdl` in order (see
//! `niwoe_niri::config`). niri notices the change and reloads by itself.
//! Validation runs `niri validate`, a subprocess, so it stays off the
//! event loop.

use std::fmt::Write as _;
use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, OnceLock};

use niwoe_niri::config::kdl_string;

static WORKER: OnceLock<Mutex<Sender<(&'static str, String)>>> = OnceLock::new();

/// Queue `content` for `generated/<name>.kdl`.
pub(crate) fn write(name: &'static str, content: String) {
    let sender = WORKER.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<(&'static str, String)>();
        let spawned = std::thread::Builder::new()
            .name("niwoe-niri-config".into())
            .spawn(move || {
                for (name, content) in rx {
                    if !niwoe_niri::config::is_included(name) {
                        tracing::warn!(
                            "niri config does not include generated/{name}.kdl; \
                             the setting is saved but niri will not apply it"
                        );
                    }
                    match niwoe_niri::config::write_generated(name, &content) {
                        Ok(()) => tracing::info!("wrote niri generated/{name}.kdl"),
                        Err(error) => tracing::warn!("generated/{name}.kdl not written: {error}"),
                    }
                }
            });
        if let Err(error) = spawned {
            tracing::warn!("niri config worker not started: {error}");
        }
        Mutex::new(tx)
    });
    if let Ok(sender) = sender.lock() {
        let _ = sender.send((name, content));
    }
}

/// Write what the user chose in earlier sessions, so niri's files match
/// `config.toml` even if one was removed. Settings never chosen are left
/// to the user's own niri config.
pub(crate) fn sync_from_config(config: &niwoe_config::NiwoeConfig) {
    if let Some(cursor) = &config.cursor {
        write("cursor", cursor_kdl(&cursor.theme, cursor.size));
    }
}

/// niri's `cursor` section: theme and size for niri and the programs it
/// starts (niri sets `XCURSOR_THEME` and `XCURSOR_SIZE` for them).
pub(crate) fn cursor_kdl(theme: &str, size: u32) -> String {
    let mut out =
        String::from("// Written by NIWOE settings. Changes here are overwritten.\ncursor {\n");
    if !theme.trim().is_empty() {
        let _ = writeln!(out, "    xcursor-theme {}", kdl_string(theme));
    }
    let _ = writeln!(out, "    xcursor-size {size}");
    out.push_str("}\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_section_has_theme_and_size() {
        let kdl = cursor_kdl("Adwaita", 32);
        assert!(kdl.contains("xcursor-theme \"Adwaita\""));
        assert!(kdl.contains("xcursor-size 32"));
        assert!(!cursor_kdl(" ", 24).contains("xcursor-theme"));
    }
}
