//! Ptyxis, the terminal: NIWOE's colours as a palette of its own,
//! `~/.local/share/org.gnome.Ptyxis/palettes/niwoe.palette`. It has a dark
//! and a light side, and Ptyxis follows the mode by itself. A changed colour
//! world is a palette of another name, as a running Ptyxis loads one only
//! once; the profile then names the new one.
//!
//! Every colour comes from the theme: text, background, accent, the status
//! colours for red, yellow and green, cyan and magenta turned from NIWOE's
//! blue. The background is that of every program window
//! (`WindowBar::ground`). Each text colour keeps
//! `Toolkit::term_text_contrast` on it; the greys (black, white, bright
//! black) keep `term_dim_contrast`.

use std::path::Path;

use niwoe_config::{Color, ThemeConfig};
use niwoe_tokens::{contrast_ratio, Palette, Toolkit, WindowBar};

use super::{gsettings, palette::Shades, Modes};

const SETTINGS: &str = "org/gnome/Ptyxis";
/// The profile of a Ptyxis that was never started.
const PROFILE: &str = "6e69776f65000000000000000000a001";
/// The palette's two names, in turn.
const NAMES: [&str; 2] = ["niwoe", "niwoe-2"];

/// Write the palette and have the profile use it, unless the user chose
/// another one.
pub(super) fn write(config_home: &Path, data_home: &Path, modes: &Modes) {
    let dir = data_home.join("org.gnome.Ptyxis").join("palettes");
    let path = |name: &str| dir.join(format!("{name}.palette"));
    let settings = gsettings::keyfile_path(config_home);
    let before = std::fs::read_to_string(&settings).unwrap_or_default();
    let known = gsettings::value(&before, SETTINGS, "default-profile-uuid");
    let profile = known.unwrap_or(PROFILE);
    let group = format!("{SETTINGS}/Profiles/{profile}");
    let used = gsettings::value(&before, &group, "palette");
    let ours = NAMES.iter().position(|name| used == Some(*name));

    let contents = palette(modes);
    let as_it_was = |name: &str| std::fs::read_to_string(path(name)).is_ok_and(|p| p == contents);
    let name = match ours {
        Some(at) if as_it_was(NAMES[at]) => NAMES[at],
        Some(at) => NAMES[1 - at],
        None => NAMES[0],
    };
    super::write_file(&path(name), &contents);

    let mut text = before.clone();
    if known.is_none() {
        let quoted = format!("'{PROFILE}'");
        let entries = [
            ("profile-uuids", format!("[{quoted}]")),
            ("default-profile-uuid", quoted),
        ];
        text = gsettings::merge(&text, SETTINGS, &entries);
    }
    // Ptyxis itself starts out dark in every mode.
    if gsettings::value(&before, SETTINGS, "interface-style").is_none() {
        let system = [("interface-style", "'system'".to_string())];
        text = gsettings::merge(&text, SETTINGS, &system);
    }
    if used.is_none() || ours.is_some() {
        text = gsettings::merge(&text, &group, &[("palette", format!("'{name}'"))]);
    }
    if text != before {
        super::write_file(&settings, &text);
    }
}

/// The 16 ANSI colours, normal then bright (`color0` … `color15`).
pub(super) fn ansi(theme: &ThemeConfig) -> [Color; 16] {
    let c = &theme.colors;
    let t = Toolkit::DEFAULT;
    let ground = WindowBar::ground(c.into());
    let text = |color: Color| {
        keep_contrast(color, c.text, |x| {
            contrast_ratio(x, ground) >= t.term_text_contrast
        })
    };
    let grey = |color: Color| {
        keep_contrast(color, c.text, |x| {
            contrast_ratio(x, ground) >= t.term_dim_contrast
        })
    };
    let red = text(c.error);
    let green = text(c.success);
    let yellow = text(c.warning);
    // Programs mean blue by blue, whatever the colour world's accent is.
    let own = match theme.appearance_is_light() {
        true => Palette::LIGHT.accent,
        false => Palette::DARK.accent,
    };
    let blue = text(own);
    let magenta = text(turn_hue(own, t.term_magenta_hue));
    let cyan = text(turn_hue(own, t.term_cyan_hue));
    let dim = grey(c.text_dim.lerp(c.background, t.term_dim));
    // "Black" and "white": on a dark terminal black is a surface and
    // white the text; on a light one the other way round. The surface
    // colours move towards the text until they read, so no colour vanishes
    // into the background.
    let (black, white, bright_white) = if theme.appearance_is_light() {
        (c.text, grey(c.surface_alt), grey(c.surface))
    } else {
        (grey(c.surface_alt), text(c.text_dim), c.text)
    };
    let bright = |color: Color| text(color.lerp(c.text, t.term_bright));
    [
        black,
        red,
        green,
        yellow,
        blue,
        magenta,
        cyan,
        white,
        dim,
        bright(red),
        bright(green),
        bright(yellow),
        bright(blue),
        bright(magenta),
        bright(cyan),
        bright_white,
    ]
}

/// Both sides in Ptyxis' own form.
fn palette(modes: &Modes) -> String {
    let mut out = String::from("[Palette]\nName=NIWOE\nPrimary=true\n");
    for (side, theme) in [("Dark", &modes.dark), ("Light", &modes.light)] {
        let c = &theme.colors;
        let ground = WindowBar::ground(c.into());
        let on_accent = Shades::of(theme).on_accent;
        out.push_str(&format!("\n[{side}]\n"));
        let mut set = |key: &str, color: Color| {
            out.push_str(&format!("{key}={}\n", color.to_hex()));
        };
        set("Foreground", c.text);
        set("Background", ground);
        set("TitlebarForeground", c.text);
        set("TitlebarBackground", ground);
        set("Cursor", c.accent);
        set("CursorForeground", on_accent);
        for (i, color) in ansi(theme).into_iter().enumerate() {
            set(&format!("Color{i}"), color);
        }
    }
    out
}

/// `color`, moved towards `towards` (the text colour) in small steps until
/// it `reads`.
fn keep_contrast(color: Color, towards: Color, reads: impl Fn(Color) -> bool) -> Color {
    let mut out = color;
    for step in 1..=20 {
        if reads(out) {
            break;
        }
        out = color.lerp(towards, step as f32 / 20.0);
    }
    out
}

/// `color` with its hue turned by `degrees`, saturation and lightness kept.
fn turn_hue(color: Color, degrees: f32) -> Color {
    let (r, g, b) = (
        color.r as f32 / 255.0,
        color.g as f32 / 255.0,
        color.b as f32 / 255.0,
    );
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let d = max - min;
    if d <= f32::EPSILON {
        return color;
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    let h = (h + degrees).rem_euclid(360.0);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0).rem_euclid(2.0) - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match h as u32 / 60 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let to = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    Color::rgba(to(r), to(g), to(b), color.a)
}

#[cfg(test)]
mod tests {
    use super::*;
    use niwoe_tokens::Look;

    fn mode(name: &str) -> ThemeConfig {
        let mut manager = niwoe_config::ThemeManager::new();
        manager.set_theme(name).unwrap();
        manager.current().config.clone()
    }

    #[test]
    fn every_colour_reads_in_every_look() {
        let t = Toolkit::DEFAULT;
        for look in Look::all() {
            let (name, theme) = (look.name(), mode(&look.name()));
            let ground = WindowBar::ground(look.palette());
            // Black on a light terminal and white on a dark one are text.
            let own: &[usize] = if look.light { &[0] } else { &[7, 15] };
            for (i, color) in ansi(&theme).into_iter().enumerate() {
                let is_text = (1..=6).contains(&i) || (9..=14).contains(&i) || own.contains(&i);
                let least = match is_text {
                    true => t.term_text_contrast,
                    false => t.term_dim_contrast,
                };
                let contrast = contrast_ratio(color, ground);
                assert!(contrast >= least, "{name} color{i}: {contrast}");
            }
        }
    }

    #[test]
    fn the_six_hues_stay_apart() {
        for name in Look::all().map(Look::name) {
            let name = name.as_str();
            let colors = ansi(&mode(name));
            for i in 1..=6 {
                for j in i + 1..=6 {
                    assert_ne!(colors[i], colors[j], "{name}: color{i} = color{j}");
                }
            }
        }
    }

    #[test]
    fn turning_the_hue_keeps_grey_and_goes_round() {
        let grey = Color::rgb(0x80, 0x80, 0x80);
        assert_eq!(turn_hue(grey, 90.0), grey);
        let red = Color::rgb(0xff, 0x00, 0x00);
        assert_eq!(turn_hue(red, 120.0), Color::rgb(0x00, 0xff, 0x00));
        assert_eq!(turn_hue(red, 360.0), red);
    }

    fn modes(world: &str) -> Modes {
        Modes {
            dark: mode(&format!("{world}dark")),
            light: mode(&format!("{world}light")),
        }
    }

    #[test]
    fn the_palette_has_both_sides_on_the_ground_of_every_window() {
        let text = palette(&modes(""));
        let (dark, light) = text.split_once("[Light]").unwrap();
        for (side, palette) in [(dark, Palette::DARK), (light, Palette::LIGHT)] {
            let ground = WindowBar::ground(palette).to_hex();
            assert!(side.contains(&format!("\nBackground={ground}\n")));
            assert_eq!(side.matches("\nColor").count(), 16);
        }
    }

    #[test]
    fn a_new_world_gets_a_new_name_and_the_users_choice_stays() {
        let dir = std::env::temp_dir().join(format!("niwoe-terminal-{}", std::process::id()));
        let settings = gsettings::keyfile_path(&dir);
        let read = || std::fs::read_to_string(&settings).unwrap();
        let used = |profile: &str| {
            let group = format!("{SETTINGS}/Profiles/{profile}");
            gsettings::value(&read(), &group, "palette").map(str::to_owned)
        };
        write(&dir, &dir, &modes(""));
        assert_eq!(used(PROFILE).as_deref(), Some("niwoe"));
        let first = read();
        assert!(first.contains("interface-style='system'"));
        write(&dir, &dir, &modes(""));
        assert_eq!(read(), first, "nothing new, nothing written");
        write(&dir, &dir, &modes("forest-"));
        assert_eq!(used(PROFILE).as_deref(), Some("niwoe-2"));

        // A Ptyxis that was used before, with a palette and a style chosen.
        let own = "[org/gnome/Ptyxis]\ndefault-profile-uuid='ab'\ninterface-style='light'\n\n\
                   [org/gnome/Ptyxis/Profiles/ab]\npalette='nord'\n";
        std::fs::write(&settings, own).unwrap();
        write(&dir, &dir, &modes(""));
        assert_eq!(read(), own);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
