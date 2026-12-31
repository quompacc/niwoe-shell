//! The GTK themes `NIWOE-Dark` and `NIWOE-Light` (GTK3 and plain GTK4) and
//! the libadwaita colours.
//!
//! Both modes are written every time. GTK reloads a theme only when its
//! name changes. A mode switch changes the name in GSettings anyway; for new
//! colours in the same mode each has a second name, and the two take turns.
//! Running programs then load the theme at once. libadwaita reads the user's
//! `gtk.css` only at start, so that file carries both palettes and picks
//! one with `prefers-color-scheme`, which follows the settings portal.

use std::fs;
use std::path::Path;

use niwoe_config::ThemeConfig;

use super::palette::{app_icon_theme, Shades};
use super::Modes;

pub(super) const GTK3_TEMPLATE: &str = include_str!("../../assets/gtk/gtk3.css.in");
pub(super) const GTK4_TEMPLATE: &str = include_str!("../../assets/gtk/gtk4.css.in");
pub(super) const LIBADWAITA_TEMPLATE: &str = include_str!("../../assets/gtk/libadwaita.css.in");

/// The two names of the generated GTK theme for a mode.
fn theme_names(theme: &ThemeConfig) -> [&'static str; 2] {
    if theme.appearance_is_light() {
        ["NIWOE-Light", "NIWOE-Light-2"]
    } else {
        ["NIWOE-Dark", "NIWOE-Dark-2"]
    }
}

/// The name to write `theme` under while programs have `in_use` loaded: the
/// same one only if nothing in it changes.
fn name_for(themes: &Path, theme: &ThemeConfig, in_use: &str) -> &'static str {
    let [first, second] = theme_names(theme);
    let loaded = if in_use == second { second } else { first };
    let same = files(theme, loaded).iter().all(|(file, wanted)| {
        fs::read_to_string(themes.join(loaded).join(file)).is_ok_and(|old| old == *wanted)
    });
    match (in_use == loaded && !same, loaded == first) {
        (false, _) => loaded,
        (true, true) => second,
        (true, false) => first,
    }
}

/// What lies in the theme's folder.
fn files(theme: &ThemeConfig, name: &str) -> [(&'static str, String); 3] {
    [
        ("index.theme", index_theme(theme, name)),
        ("gtk-3.0/gtk.css", substitute(GTK3_TEMPLATE, theme)),
        ("gtk-4.0/gtk.css", substitute(GTK4_TEMPLATE, theme)),
    ]
}

/// The names the dark and the light theme now have.
pub(super) struct Names {
    pub(super) dark: &'static str,
    pub(super) light: &'static str,
}

/// `in_use` is the theme GSettings names at the moment.
pub(super) fn write(config_home: &Path, data_home: &Path, modes: &Modes, in_use: &str) -> Names {
    let themes = data_home.join("themes");
    let write = |theme: &ThemeConfig| {
        let name = name_for(&themes, theme, in_use);
        for (file, contents) in files(theme, name) {
            super::write_file(&themes.join(name).join(file), &contents);
        }
        name
    };
    let names = Names {
        dark: write(&modes.dark),
        light: write(&modes.light),
    };
    remove_single_theme(&themes.join("NIWOE"));
    super::write_if_ours(
        &config_home.join("gtk-4.0").join("gtk.css"),
        &libadwaita_css(modes),
    );
    names
}

/// Earlier versions wrote one theme `NIWOE` for the active mode.
fn remove_single_theme(dir: &Path) {
    let ours = fs::read_to_string(dir.join("index.theme"))
        .is_ok_and(|text| super::is_niwoe_generated(&text));
    if ours {
        if let Err(e) = fs::remove_dir_all(dir) {
            tracing::warn!("theme_export: remove {:?}: {}", dir, e);
        }
    }
}

/// libadwaita's colour variables for both modes; light is the default.
pub(super) fn libadwaita_css(modes: &Modes) -> String {
    format!(
        "/*\n \
         * NIWOE colours for libadwaita, GENERATED from niwoe-tokens by\n \
         * theme_export. Changes here are overwritten; edit the template\n \
         * crates/niwoe-shell/assets/gtk/libadwaita.css.in instead.\n \
         *\n \
         * libadwaita draws its own widgets and ignores GTK themes, but takes\n \
         * these colour variables from the user's gtk.css.\n \
         */\n\n\
         :root {{\n{light}}}\n\n\
         @media (prefers-color-scheme: dark) {{\n  :root {{\n{dark}  }}\n}}\n\n{signs}",
        signs = window_signs(),
        light = variables(&modes.light).replace("    --", "  --"),
        dark = variables(&modes.dark),
    )
}

/// Breeze has arrows on the window buttons; NIWOE's own windows have a line
/// and a square, as Adwaita, which every GTK program brings along.
/// The buttons name their icon themselves, `-gtk-icon-source` does not count:
/// so theirs is shrunk to nothing and ours lies behind it. Not the short
/// `background`, that would take the button's circle away.
fn window_signs() -> String {
    let sign = |on: &str, name: &str| {
        format!(
            "{on} > image {{\n  -gtk-icon-transform: scale(0);\n  background-image: -gtk-recolor(url(\"file:///usr/share/icons/Adwaita/symbolic/ui/window-{name}-symbolic.svg\"));\n  background-position: center;\n  background-repeat: no-repeat;\n  background-size: 16px;\n}}\n"
        )
    };
    sign("windowcontrols > button.minimize", "minimize")
        + &sign("windowcontrols > button.maximize", "maximize")
        + &sign(
            "window.maximized windowcontrols > button.maximize",
            "restore",
        )
}

/// One mode's variables. In high contrast also the opacities libadwaita
/// itself takes then, for clearer lines and secondary text.
fn variables(theme: &ThemeConfig) -> String {
    let mut out = substitute(LIBADWAITA_TEMPLATE, theme);
    if niwoe_tokens::Palette::from(&theme.colors).is_high_contrast() {
        out.push_str("    --border-opacity: 50%;\n    --dim-opacity: 90%;\n");
        out.push_str("    --disabled-opacity: 40%;\n");
    }
    out
}

/// Fill the `@@NAME@@` placeholders of a template with the palette.
pub(super) fn substitute(template: &str, theme: &ThemeConfig) -> String {
    let c = &theme.colors;
    let s = Shades::of(theme);
    let light = theme.appearance_is_light();
    let words = [
        ("@@DARK_SUFFIX@@", if light { "" } else { "-dark" }),
        ("@@LIGHT_OR_DARK@@", if light { "light" } else { "dark" }),
    ];
    let colors = [
        ("@@BG@@", c.background),
        ("@@SURFACE@@", c.surface),
        ("@@SURFACE_ALT@@", c.surface_alt),
        ("@@BORDER@@", c.border),
        ("@@TEXT@@", c.text),
        ("@@TEXT_DIM@@", c.text_dim),
        ("@@ACCENT@@", c.accent),
        ("@@ACCENT_ALT@@", c.accent_alt),
        ("@@ERROR@@", c.error),
        ("@@WARNING@@", c.warning),
        ("@@SUCCESS@@", c.success),
        ("@@SEL_FG@@", s.on_accent),
        ("@@ERROR_FG@@", s.on_error),
        ("@@WARNING_FG@@", s.on_warning),
        ("@@SUCCESS_FG@@", s.on_success),
        ("@@CONTROL@@", s.control),
        ("@@CONTROL_HOVER@@", s.control_hover),
        ("@@CONTROL_PRESSED@@", s.control_pressed),
        ("@@KNOB@@", s.knob),
        ("@@KNOB_HOVER@@", s.knob_hover),
        ("@@SCROLL@@", s.scroll),
        ("@@SCROLL_HOVER@@", s.scroll_hover),
    ];
    let mut out = template.to_string();
    for (key, word) in words {
        out = out.replace(key, word);
    }
    for (key, color) in colors {
        out = out.replace(key, &color.to_hex());
    }
    out
}

pub(super) fn index_theme(theme: &ThemeConfig, name: &str) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=X-GNOME-Metatheme\n\
         Name={name}\n\
         Comment=Generated by NIWOE from niwoe-tokens, do not edit\n\n\
         [X-GNOME-Metatheme]\n\
         GtkTheme={name}\n\
         IconTheme={icons}\n",
        icons = app_icon_theme(theme),
    )
}
