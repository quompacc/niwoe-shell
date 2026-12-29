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
    // Written when niri starts the next time, see `sync_from_config`.
    if crate::session_env::on_niwoe() {
        return;
    }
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
/// to the user's own niri config, except the cursor: NIWOE's is Breeze
/// (Adwaita when Breeze is not installed).
pub(crate) fn sync_from_config(config: &niwoe_config::NiwoeConfig) {
    let cursor = config.cursor.clone().unwrap_or_default();
    let theme = crate::cursor::installed_or_fallback(&cursor.theme);
    crate::session_env::set_cursor(&theme, cursor.size);
    write("cursor", cursor_kdl(&theme, cursor.size));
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
            "        xkb {{\n            layout {}",
            kdl_string(layout)
        );
        if let Some(variant) = &input.keyboard_variant {
            let _ = writeln!(keyboard, "            variant {}", kdl_string(variant));
        }
        keyboard.push_str("        }\n");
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
/// und Fokus"), the window shadow (`Elevation::WINDOW`, fainter in the
/// light mode and on inactive windows) and the inactive terminal's glass
/// (`TerminalGlass::inactive`). The focus ring's width and the terminal's
/// blur rule stay in the user's `config.kdl`, which also keeps dark
/// fallbacks for when this file is missing.
pub(crate) fn appearance_kdl(theme: &niwoe_config::ThemeConfig) -> String {
    use niwoe_config::Color;
    use niwoe_tokens::Elevation;
    let accent = theme.colors.accent;
    let hex = format!("#{:02x}{:02x}{:02x}", accent.r, accent.g, accent.b);
    let light = theme.appearance_is_light();
    let inactive = niwoe_tokens::TerminalGlass::of(&(&theme.colors).into()).inactive;
    let compact = crate::bar_place::compact();
    // Compact switches the shadow off for all windows but the floating.
    let floating = if compact { "on\n        " } else { "" };
    let floating = shadow_kdl(Elevation::CARD, light, floating);
    // The fine edge of floating windows: accent while active (it joins the
    // thinner focus ring), a neutral rim while inactive.
    let edge = if light {
        Color {
            a: Elevation::EDGE_ALPHA_LIGHT,
            ..theme.colors.border
        }
    } else {
        Color {
            a: Elevation::EDGE_ALPHA_DARK,
            ..niwoe_tokens::Interaction::DEFAULT.neutral_hover
        }
    };
    let edge = format!("#{:02x}{:02x}{:02x}{:02x}", edge.r, edge.g, edge.b, edge.a);
    let ground = theme.colors.background.to_hex();
    // A window that asks for attention; niri's own colour is a dark red.
    let urgent = theme.colors.warning.to_hex();
    let ring = Elevation::WINDOW_RING_WIDTH - Elevation::EDGE_WIDTH;
    let width = Elevation::EDGE_WIDTH;
    let layout = if compact {
        compact_layout(theme)
    } else {
        let tiled = shadow_kdl(Elevation::WINDOW, light, "on\n        spread 0\n        ");
        format!(
            "layout {{\n    focus-ring {{\n        active-color \"{hex}\"\n        \
             inactive-color \"{hex}00\"\n        urgent-color \"{urgent}\"\n    }}\n\n    \
             // Windows float like the shell's glass, below the cards.\n    \
             {tiled}}}\n"
        )
    };
    format!(
        "// Written by NIWOE settings. Changes here are overwritten.\n\
         {layout}\n\
         // The ground behind the workspaces in the overview.\n\
         overview {{\n    backdrop-color \"{ground}\"\n}}\n\n\
         // Floating windows lie above the tiled ones: the cards' shadow.\n\
         window-rule {{\n    match is-floating=true\n    {floating}    \
         focus-ring {{\n        width {ring}\n    }}\n    \
         border {{\n        on\n        width {width}\n        active-color \"{hex}\"\n        \
         inactive-color \"{edge}\"\n        urgent-color \"{urgent}\"\n    }}\n}}\n\n\
         // The inactive tiled terminal shows more of the blurred wallpaper;\n\
         // a floating one lies over other windows and keeps its cover.\n\
         window-rule {{\n    match app-id=\"^kitty$\" is-active=false is-floating=false\n    \
         opacity {inactive:.2}\n}}\n{PICTURE_WINDOWS}",
    )
}

/// The image viewer and the player: the picture is the window. It opens free
/// at the size it asks for, in the middle, with nothing drawn around it but its shadow.
/// Here and not in config.kdl, because the rules above would win over it.
/// The preview opens the same way but keeps the edge of floating windows:
/// a dark page over a dark window would have none. So do the settings and the
/// store: one glances at them beside the work.
const PICTURE_WINDOWS: &str = "\n// The image viewer and the player: the picture is the window.\n\
     window-rule {\n    match app-id=r#\"^org\\.niwoe\\.(Viewer|Player)$\"#\n    open-floating true\n    \
     default-column-width {}\n    default-window-height {}\n    \
     focus-ring {\n        off\n    }\n    border {\n        off\n    }\n}\n\
     window-rule {\n    match app-id=r#\"^org\\.niwoe\\.(Preview|Settings|Store)$\"#\n    open-floating true\n    \
     default-column-width {}\n    default-window-height {}\n}\n\
     // Dialogs of the portals (printing) lie over the window that asked.\n\
     window-rule {\n    match app-id=r#\"^xdg-desktop-portal-(gnome|gtk)$\"#\n    \
     open-floating true\n}\n";

/// niri's `shadow` block for one elevation; inactive windows cast
/// `Elevation::WINDOW_INACTIVE` of the opacity. Only outside the window.
fn shadow_kdl(level: niwoe_tokens::Elevation, light: bool, head: &str) -> String {
    let alpha = |a: f32| (a.clamp(0.0, 1.0) * 255.0).round() as u8;
    let active = alpha(level.alpha(light));
    let resting = alpha(level.alpha(light) * niwoe_tokens::Elevation::WINDOW_INACTIVE);
    format!(
        "shadow {{\n        {head}softness {}\n        offset x=0 y={}\n        \
         draw-behind-window false\n        color \"#000000{active:02x}\"\n        \
         inactive-color \"#000000{resting:02x}\"\n    }}\n",
        level.blur, level.offset_y
    )
}

/// Hand the active mode's colours to niri.
pub(crate) fn sync_appearance(theme: &niwoe_config::ThemeConfig) {
    write("appearance", appearance_kdl(theme));
}

/// Every window opens free, and programs may draw their title bar: there it
/// is dragged. They choose their size themselves.
const FREE_WINDOWS: &str = "\nprefer-no-csd false\n\nwindow-rule {\n    open-floating true\n    \
     default-column-width {}\n    default-window-height {}\n}\n";

/// Windows of the compact layout: square, a few pixels apart, no shadow.
/// A line inside each window takes the place of the ring around it, which
/// would lie on its neighbours; its colour tells the active one.
fn compact_layout(theme: &niwoe_config::ThemeConfig) -> String {
    let accent = theme.colors.accent.to_hex();
    let quiet = theme.colors.border.to_hex();
    let urgent = theme.colors.warning.to_hex();
    let width = niwoe_tokens::Elevation::EDGE_WIDTH;
    let gap = niwoe_tokens::Taskbar::DEFAULT.window_gap;
    format!(
        "layout {{\n    gaps {gap}\n    focus-ring {{\n        off\n    }}\n    \
         border {{\n        on\n        width {width}\n        active-color \"{accent}\"\n        \
         inactive-color \"{quiet}\"\n        urgent-color \"{urgent}\"\n    }}\n    \
         shadow {{\n        off\n    }}\n}}\n\n\
         window-rule {{\n    geometry-corner-radius 0\n}}\n{}",
        if crate::bar_place::free_windows() {
            FREE_WINDOWS
        } else {
            ""
        }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// niri takes the last rule that matches: the viewer's must come after
    /// the one that gives floating windows an edge.
    #[test]
    fn the_picture_window_has_no_edge() {
        let kdl = appearance_kdl(&niwoe_config::ThemeConfig::default());
        assert!(kdl.contains("portal-(gnome|gtk)$\"#\n    open-floating true\n}\n"));
        let rule = kdl.find("(Viewer|Player)").unwrap();
        assert!(kdl.rfind("is-floating=true").unwrap() < rule);
        let rule = &kdl[rule..];
        assert!(rule.contains("focus-ring {\n        off"));
        assert!(rule.contains("border {\n        off"));
    }

    #[test]
    fn the_focus_ring_takes_the_accent_of_the_mode() {
        let mut manager = niwoe_config::ThemeManager::new();
        for (mode, accent) in [("dark", "#6ea8ff"), ("light", "#1d57c2")] {
            manager.set_theme(mode).unwrap();
            let kdl = appearance_kdl(&manager.current().config);
            assert!(
                kdl.contains(&format!("active-color \"{accent}\"")),
                "{mode}: {kdl}"
            );
            assert!(kdl.contains(&format!("inactive-color \"{accent}00\"")));
            assert!(kdl.contains("layout {") && kdl.contains("focus-ring {"));
            let urgent = manager.current().config.colors.warning.to_hex();
            assert_eq!(
                kdl.matches(&format!("urgent-color \"{urgent}\"")).count(),
                2
            );
            let ground = manager.current().config.colors.background.to_hex();
            assert!(kdl.contains(&format!("overview {{\n    backdrop-color \"{ground}\"")));
            // The ring's width stays in the user's config.kdl; only the
            // floating windows' rule narrows it.
            let layout = &kdl[..kdl.find("window-rule").unwrap()];
            assert!(!layout.contains("width"));
        }
    }

    #[test]
    fn the_compact_layout_leaves_a_breath_between_windows() {
        let mut manager = niwoe_config::ThemeManager::new();
        manager.set_theme("light").unwrap();
        let kdl = crate::bar_place::with_layout(niwoe_config::DesktopLayout::Compact, || {
            appearance_kdl(&manager.current().config)
        });
        // niri refuses a file with two.
        assert_eq!(kdl.matches("\nlayout {").count(), 1);
        for part in [
            "gaps 4",
            "geometry-corner-radius 0",
            "active-color \"#1d57c2\"",
        ] {
            assert!(kdl.contains(part), "{part}: {kdl}");
        }
        assert!(kdl.contains("focus-ring {\n        off"));
        assert_eq!(kdl.matches('{').count(), kdl.matches('}').count(), "{kdl}");
        if let Ok(path) = std::env::var("NIWOE_COMPACT_KDL") {
            std::fs::write(path, kdl).unwrap();
        }
    }

    #[test]
    fn only_the_free_layout_opens_every_window_free() {
        use niwoe_config::DesktopLayout;
        let theme = niwoe_config::ThemeConfig::default();
        for layout in DesktopLayout::ALL {
            let kdl = crate::bar_place::with_layout(layout, || appearance_kdl(&theme));
            let free = layout == DesktopLayout::CompactFree;
            // The image viewer and the player always do.
            let all = kdl.replace(PICTURE_WINDOWS, "");
            assert_eq!(all.contains("open-floating true"), free, "{layout:?}");
            assert_eq!(kdl.matches('{').count(), kdl.matches('}').count());
            assert!(!kdl.contains("{{") && !kdl.contains("}}"));
        }
    }

    #[test]
    fn windows_cast_the_window_shadow_fainter_when_light_or_inactive() {
        let mut manager = niwoe_config::ThemeManager::new();
        for (mode, active, inactive) in [("dark", "73", "45"), ("light", "29", "18")] {
            manager.set_theme(mode).unwrap();
            let kdl = appearance_kdl(&manager.current().config);
            assert!(
                kdl.contains("shadow {\n        on\n        spread 0\n"),
                "{kdl}"
            );
            // Floating windows: the cards' shadow, 0 24px 60px.
            assert!(kdl.contains("match is-floating=true\n    shadow {\n        softness 60\n"));
            assert!(kdl.contains("offset x=0 y=24\n"));
            assert!(kdl.contains("softness 30\n") && kdl.contains("offset x=0 y=10\n"));
            assert!(kdl.contains("draw-behind-window false"));
            assert_eq!(kdl.matches('{').count(), kdl.matches('}').count(), "{kdl}");
            // Floating windows: a 1 px edge plus a 1 px ring, as wide as
            // the 2 px ring of a tiled window.
            assert!(kdl.contains("focus-ring {\n        width 1\n    }\n    border {\n        on\n        width 1\n"), "{kdl}");
            assert!(
                kdl.contains(&format!("color \"#000000{active}\"")),
                "{mode}: {kdl}"
            );
            assert!(
                kdl.contains(&format!("inactive-color \"#000000{inactive}\"")),
                "{mode}: {kdl}"
            );
        }
    }

    #[test]
    fn the_inactive_terminal_thins_per_mode() {
        let mut manager = niwoe_config::ThemeManager::new();
        for (mode, opacity) in [("dark", "0.72"), ("light", "0.66")] {
            manager.set_theme(mode).unwrap();
            let kdl = appearance_kdl(&manager.current().config);
            assert!(
                kdl.contains("match app-id=\"^kitty$\" is-active=false is-floating=false"),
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
            keyboard_variant: Some("fr".into()),
            repeat_rate: Some(35),
            mouse_speed: Some(0.0),
            touchpad_tap: Some(false),
            ..Default::default()
        };
        let kdl = input_kdl(&input);
        assert!(kdl.contains("layout \"ch\"\n            variant \"fr\"\n        }"));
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
