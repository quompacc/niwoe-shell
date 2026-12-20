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
    if !config.outputs.is_empty() {
        write(
            "outputs",
            crate::display_settings::outputs_kdl(&config.outputs),
        );
    }
    if !config.input.is_empty() {
        write("input", input_kdl(&config.input));
    }
    if !config.workspaces.is_empty() {
        write(
            "workspaces",
            crate::workspace_settings::kdl(&config.workspaces),
        );
    }
}

/// niri's `input` section with only the chosen values. niri flags such as
/// `tap` cannot be switched off from an included file, so "off" means the
/// flag is left out; NIWOE's own niri config does not set them.
pub(crate) fn input_kdl(input: &niwoe_config::InputConfig) -> String {
    let mut keyboard = String::new();
    if let Some(layout) = &input.keyboard_layout {
        let _ = writeln!(
            keyboard,
            "        xkb {{\n            layout {}\n        }}",
            kdl_string(layout)
        );
    }
    if let Some(delay) = input.repeat_delay {
        let _ = writeln!(keyboard, "        repeat-delay {delay}");
    }
    if let Some(rate) = input.repeat_rate {
        let _ = writeln!(keyboard, "        repeat-rate {rate}");
    }
    let mut mouse = String::new();
    if let Some(speed) = input.mouse_speed {
        let _ = writeln!(mouse, "        accel-speed {}", kdl_float(speed));
    }
    let mut touchpad = String::new();
    if input.touchpad_tap == Some(true) {
        touchpad.push_str("        tap\n");
    }
    if input.touchpad_natural_scroll == Some(true) {
        touchpad.push_str("        natural-scroll\n");
    }
    if let Some(speed) = input.touchpad_speed {
        let _ = writeln!(touchpad, "        accel-speed {}", kdl_float(speed));
    }
    let mut out =
        String::from("// Written by NIWOE settings. Changes here are overwritten.\ninput {\n");
    for (name, body) in [
        ("keyboard", keyboard),
        ("mouse", mouse),
        ("touchpad", touchpad),
    ] {
        if !body.is_empty() {
            let _ = write!(out, "    {name} {{\n{body}    }}\n");
        }
    }
    out.push_str("}\n");
    out
}

/// KDL reads `0` as an integer; niri wants a float for accel-speed.
fn kdl_float(value: f64) -> String {
    let text = format!("{value}");
    if text.contains('.') {
        text
    } else {
        format!("{text}.0")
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

/// niri's focus ring in the accent of the active mode (DESIGN.md, "Kontrast
/// und Fokus"). Only the colours: width and the rest stay in the user's
/// `config.kdl`, which also keeps the dark accent for when this file is
/// missing. Also the inactive terminal's glass (`TerminalGlass::inactive`):
/// the blur rule itself is static and lives in `config.kdl`.
pub(crate) fn appearance_kdl(theme: &niwoe_config::ThemeConfig) -> String {
    let accent = theme.colors.accent;
    let hex = format!("#{:02x}{:02x}{:02x}", accent.r, accent.g, accent.b);
    let inactive = niwoe_tokens::TerminalGlass::of(theme.appearance_is_light()).inactive;
    format!(
        "// Written by NIWOE settings. Changes here are overwritten.\n\
         layout {{\n    focus-ring {{\n        active-color \"{hex}\"\n        \
         inactive-color \"{hex}00\"\n    }}\n}}\n\n\
         // The inactive terminal shows more of the blurred wallpaper.\n\
         window-rule {{\n    match app-id=\"^kitty$\" is-active=false\n    \
         opacity {inactive:.2}\n}}\n"
    )
}

/// Hand the active mode's colours to niri.
pub(crate) fn sync_appearance(theme: &niwoe_config::ThemeConfig) {
    write("appearance", appearance_kdl(theme));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_focus_ring_takes_the_accent_of_the_mode() {
        let mut manager = niwoe_config::ThemeManager::new();
        for (mode, accent) in [("dark", "#6ea8ff"), ("light", "#1f5fd1")] {
            manager.set_theme(mode).unwrap();
            let kdl = appearance_kdl(&manager.current().config);
            assert!(
                kdl.contains(&format!("active-color \"{accent}\"")),
                "{mode}: {kdl}"
            );
            assert!(kdl.contains(&format!("inactive-color \"{accent}00\"")));
            assert!(kdl.contains("layout {") && kdl.contains("focus-ring {"));
            assert!(!kdl.contains("width"));
        }
    }

    #[test]
    fn the_inactive_terminal_is_thinner_glass_in_the_dark_mode() {
        let mut manager = niwoe_config::ThemeManager::new();
        for (mode, opacity) in [("dark", "0.85"), ("light", "0.90")] {
            manager.set_theme(mode).unwrap();
            let kdl = appearance_kdl(&manager.current().config);
            assert!(
                kdl.contains("match app-id=\"^kitty$\" is-active=false"),
                "{kdl}"
            );
            assert!(
                kdl.contains(&format!("opacity {opacity}\n")),
                "{mode}: {kdl}"
            );
        }
    }

    #[test]
    fn input_section_has_only_chosen_values() {
        let input = niwoe_config::InputConfig {
            keyboard_layout: Some("ch".into()),
            repeat_rate: Some(35),
            mouse_speed: Some(0.0),
            touchpad_tap: Some(false),
            ..Default::default()
        };
        let kdl = input_kdl(&input);
        assert!(kdl.contains("layout \"ch\""));
        assert!(kdl.contains("repeat-rate 35"));
        assert!(!kdl.contains("repeat-delay"));
        assert!(kdl.contains("accel-speed 0.0"));
        assert!(!kdl.contains("touchpad"));
        assert!(!kdl.contains("tap"));
    }

    #[test]
    fn cursor_section_has_theme_and_size() {
        let kdl = cursor_kdl("Adwaita", 32);
        assert!(kdl.contains("xcursor-theme \"Adwaita\""));
        assert!(kdl.contains("xcursor-size 32"));
        assert!(!cursor_kdl(" ", 24).contains("xcursor-theme"));
    }
}
