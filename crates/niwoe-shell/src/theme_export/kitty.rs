//! kitty, the NIWOE terminal: its colours for the active mode in
//! `~/.config/kitty/niwoe-theme.conf`, which NIWOE's `kitty.conf` takes in
//! with `globinclude` (no error while the file is missing). Running kitty
//! windows reload their configuration on `SIGUSR1`, so a mode switch
//! reaches them at once; kitty's own `*-theme.auto.conf` would need the
//! desktop portal's colour scheme, which the NIWOE session does not run.
//!
//! Every colour comes from the theme: text, background, accent, the status
//! colours for red, yellow and green, cyan and magenta turned from the
//! accent's hue. The background is the glass of every program window
//! (`WindowBar::ground`), so the window's buttons, which the compositor lays
//! over it, do not stand out. The text colours follow the measured
//! wallpaper, so the file is rewritten when it or the mode changes. Each
//! keeps `Toolkit::term_text_contrast` on that glass over the
//! wallpaper (inactive, thinner, `term_dim_contrast`); the greys (black,
//! white, bright black) keep `term_dim_contrast`.

use std::path::{Path, PathBuf};

use niwoe_config::{Color, ThemeConfig};
use niwoe_tokens::{Backdrop, Palette, TerminalGlass, Toolkit, WindowBar};

use super::palette::Shades;

/// The file NIWOE owns next to the user's `kitty.conf`.
pub(super) fn theme_path(config_home: &Path) -> PathBuf {
    config_home.join("kitty").join("niwoe-theme.conf")
}

/// The glass behind the terminal's text.
#[derive(Clone, Copy)]
struct Glass {
    tint: Color,
    cover: f32,
    backdrop: Backdrop,
    thin: TerminalGlass,
}

impl Glass {
    fn of(theme: &ThemeConfig, backdrop: Backdrop) -> Glass {
        let palette = Palette::from(&theme.colors);
        let blurred = matches!(backdrop, Backdrop::Blurred { .. });
        let ground = WindowBar::ground(palette.on_glass(), blurred);
        Glass {
            tint: Color {
                a: u8::MAX,
                ..ground
            },
            cover: f32::from(ground.a) / 255.0,
            backdrop,
            thin: TerminalGlass::of(&palette),
        }
    }

    /// (active, inactive) contrast of `text`, the lowest over the backdrop.
    fn contrast(self, text: Color) -> (f32, f32) {
        self.thin
            .contrast(text, self.tint, self.cover, self.backdrop)
    }
}

/// Write the terminal file for `theme`, whose glass cover was measured
/// over `backdrop` (the wallpaper behind the cards).
pub(super) fn write(config_home: &Path, theme: &ThemeConfig, backdrop: Backdrop) {
    let path = theme_path(config_home);
    let before = std::fs::read_to_string(&path).ok();
    let contents = theme_conf(theme, backdrop);
    super::write_if_ours(&path, &contents);
    let changed = before.as_deref() != Some(contents.as_str());
    // Tests write into a temporary folder and must not touch the kitty
    // windows of whoever runs them.
    if cfg!(not(test)) && changed && std::fs::read_to_string(&path).is_ok_and(|now| now == contents)
    {
        reload_running();
    }
}

/// The 16 ANSI colours, normal then bright (`color0` … `color15`).
pub(super) fn ansi(theme: &ThemeConfig, backdrop: Backdrop) -> [Color; 16] {
    let c = &theme.colors;
    let t = Toolkit::DEFAULT;
    let glass = Glass::of(theme, backdrop);
    let text = |color: Color| {
        keep_contrast(color, c.text, |x| {
            let (active, inactive) = glass.contrast(x);
            active >= t.term_text_contrast && inactive >= t.term_dim_contrast
        })
    };
    let grey = |color: Color| {
        keep_contrast(color, c.text, |x| {
            glass.contrast(x).0 >= t.term_dim_contrast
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

pub(super) fn theme_conf(theme: &ThemeConfig, backdrop: Backdrop) -> String {
    let c = &theme.colors;
    let glass = Glass::of(theme, backdrop);
    let on_accent = Shades::of(theme).on_accent;
    let mode = if theme.appearance_is_light() {
        "hell"
    } else {
        "dunkel"
    };
    let mut s = format!(
        "# Generated by NIWOE (theme_export) for the {mode} mode. Managed file:\n\
         # changes here are overwritten. Your own colours belong in kitty.conf\n\
         # after its globinclude line.\n\n"
    );
    s.push_str(&format!("{:<24}{:.3}\n", "background_opacity", glass.cover));
    // At 100 % the size stays the one in kitty.conf.
    let percent = theme.fonts.text_percent;
    if percent != niwoe_config::Access::default().text_percent {
        let size = Toolkit::DEFAULT.term_font_size * percent as f32 / 100.0;
        s.push_str(&format!("{:<24}{size}\n", "font_size"));
    }
    let mut set = |key: &str, color: Color| {
        s.push_str(&format!("{key:<24}{}\n", color.to_hex()));
    };
    set("foreground", c.text);
    set("background", glass.tint);
    set("selection_foreground", on_accent);
    set("selection_background", c.accent);
    set("cursor", c.accent);
    set("cursor_text_color", glass.tint);
    set("cursor_trail_color", c.accent);
    set("url_color", c.accent);
    set("active_border_color", c.accent);
    set("inactive_border_color", c.border);
    set("bell_border_color", c.warning);
    set("tab_bar_background", glass.tint);
    set("active_tab_foreground", on_accent);
    set("active_tab_background", c.accent);
    set("inactive_tab_foreground", c.text_dim);
    set("inactive_tab_background", c.surface_alt);
    set("mark1_foreground", on_accent);
    set("mark1_background", c.accent);
    for (i, color) in ansi(theme, backdrop).into_iter().enumerate() {
        set(&format!("color{i}"), color);
    }
    s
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

/// Ask the running kitty processes of this session to reload their configuration.
/// Runs on a mode switch only, never in a loop.
fn reload_running() {
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return;
    };
    // SAFETY: getuid has no preconditions.
    let uid = unsafe { libc::getuid() };
    for entry in entries.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|n| n.parse::<libc::pid_t>().ok())
        else {
            continue;
        };
        let dir = entry.path();
        let is_kitty = std::fs::read_to_string(dir.join("comm")).is_ok_and(|c| c.trim() == "kitty");
        let mine = std::os::unix::fs::MetadataExt::uid(&match entry.metadata() {
            Ok(meta) => meta,
            Err(_) => continue,
        }) == uid;
        if is_kitty && mine && of_this_session(&dir) && takes_reload(&dir) {
            // SAFETY: a signal to a process of the same user; kitty reloads
            // its configuration on SIGUSR1.
            if unsafe { libc::kill(pid, libc::SIGUSR1) } != 0 {
                tracing::debug!(pid, "theme_export: kitty not signalled");
            }
        }
    }
}

/// Whether the process was started in this session. A second desktop of the
/// same user (one tried out in a window) leaves the others alone.
fn of_this_session(process: &std::path::Path) -> bool {
    let Some(ours) = std::env::var_os("XDG_RUNTIME_DIR") else {
        return true;
    };
    let ours = [b"XDG_RUNTIME_DIR=", ours.as_encoded_bytes()].concat();
    std::fs::read(process.join("environ"))
        .is_ok_and(|all| all.split(|b| *b == 0).any(|entry| entry == ours))
}

/// Whether the process is ready for the signal. One that is only starting
/// would be ended by it, and it reads the new configuration anyway.
fn takes_reload(process: &std::path::Path) -> bool {
    std::fs::read_to_string(process.join("status")).is_ok_and(|status| takes(&status))
}

/// Whether `SIGUSR1` does not end the process of this `/proc/…/status`:
/// kitty blocks it and reads it from a descriptor.
fn takes(status: &str) -> bool {
    let holds = |line: &str| {
        let mask = line
            .strip_prefix("SigBlk:")
            .or_else(|| line.strip_prefix("SigCgt:"))?;
        let mask = u64::from_str_radix(mask.trim(), 16).ok()?;
        Some(mask & (1 << (libc::SIGUSR1 - 1)) != 0)
    };
    status.lines().filter_map(holds).any(|held| held)
}

#[cfg(test)]
mod tests {
    use super::*;
    use niwoe_tokens::Look;

    #[test]
    fn a_kitty_that_is_only_starting_is_left_alone() {
        // As read from a running one, and from one in its first moments.
        let running = "SigBlk:\t0000000000014a03\nSigCgt:\t0000000100000002\n";
        let starting = "SigBlk:\t0000000000000000\nSigCgt:\t0000000100000002\n";
        assert!(takes(running));
        assert!(!takes(starting));
        assert!(!takes("Name:\tkitty\n"));
    }

    /// The cards' glass over the two default wallpapers, as the shell
    /// measured them in the VM (cards: whole picture, 20.12.2026).
    const LIGHT_PICTURE: Backdrop = Backdrop::Blurred {
        darkest: 113,
        brightest: 247,
    };
    const DARK_PICTURE: Backdrop = Backdrop::Blurred {
        darkest: 8,
        brightest: 184,
    };

    /// The mode's theme with the cards' cover over `backdrop`, as the
    /// shell sets it (the terminal has its own).
    fn mode_over(name: &str, backdrop: Backdrop) -> ThemeConfig {
        let mut manager = niwoe_config::ThemeManager::new();
        manager.set_theme(name).unwrap();
        let mut theme = manager.current().config.clone();
        let palette = crate::ui::tokens::palette_from_config(&theme);
        theme.decorations.glass_alpha =
            f32::from(niwoe_tokens::glass_alpha(palette, backdrop)) / 255.0;
        theme
    }

    fn mode(name: &str) -> ThemeConfig {
        mode_over(name, LIGHT_PICTURE)
    }

    #[test]
    fn every_colour_reads_on_the_glass_over_any_wallpaper() {
        let t = Toolkit::DEFAULT;
        let levels: Vec<u8> = (0..=255).step_by(15).collect();
        let mut backdrops = vec![LIGHT_PICTURE, DARK_PICTURE, Backdrop::Unblurred];
        for &darkest in &levels {
            for &brightest in levels.iter().filter(|&&b| b >= darkest) {
                backdrops.push(Backdrop::Blurred { darkest, brightest });
            }
        }
        for name in Look::all().map(Look::name) {
            let name = name.as_str();
            for &backdrop in &backdrops {
                let theme = mode_over(name, backdrop);
                let glass = Glass::of(&theme, backdrop);
                let colors = ansi(&theme, backdrop);
                let light = theme.appearance_is_light();
                // Black on a light terminal and white on a dark one are text.
                let mut text: Vec<usize> = vec![1, 2, 3, 4, 5, 6, 9, 10, 11, 12, 13, 14];
                text.extend(if light { [0, 0] } else { [7, 15] });
                for (i, &color) in colors.iter().enumerate() {
                    let (active, inactive) = glass.contrast(color);
                    assert!(
                        active >= t.term_dim_contrast,
                        "{name} {backdrop:?} color{i}: {active}"
                    );
                    if text.contains(&i) {
                        assert!(active >= t.term_text_contrast, "{name} color{i}: {active}");
                        assert!(
                            inactive >= t.term_dim_contrast,
                            "{name} color{i}: {inactive}"
                        );
                    }
                }
                let (active, inactive) = glass.contrast(theme.colors.text);
                assert!(
                    active >= t.term_text_contrast,
                    "{name} {backdrop:?}: {active}"
                );
                assert!(
                    inactive >= t.term_dim_contrast,
                    "{name} {backdrop:?}: {inactive}"
                );
            }
        }
    }

    #[test]
    fn normal_text_reads_in_an_inactive_window_over_the_mode_s_picture() {
        for look in Look::all() {
            let name = &look.name();
            let picture = match look.light {
                true => LIGHT_PICTURE,
                false => DARK_PICTURE,
            };
            let theme = mode_over(name, picture);
            let (_, inactive) = Glass::of(&theme, picture).contrast(theme.colors.text);
            assert!(inactive >= 4.5, "{name}: {inactive}");
        }
    }

    #[test]
    fn the_six_hues_stay_apart() {
        for name in Look::all().map(Look::name) {
            let name = name.as_str();
            let colors = ansi(&mode(name), LIGHT_PICTURE);
            for i in 1..=6 {
                for j in i + 1..=6 {
                    assert_ne!(colors[i], colors[j], "{name}: color{i} = color{j}");
                }
            }
        }
    }

    #[test]
    fn the_file_is_marked_as_niwoe_s_own_and_follows_the_mode() {
        let dark = theme_conf(&mode_over("dark", DARK_PICTURE), DARK_PICTURE);
        let light = theme_conf(&mode_over("light", LIGHT_PICTURE), LIGHT_PICTURE);
        assert!(super::super::is_niwoe_generated(&dark));
        assert_ne!(dark, light);
        // The file manager's tint and cover, whatever the wallpaper.
        for (conf, palette) in [(&dark, Palette::DARK), (&light, Palette::LIGHT)] {
            let ground = WindowBar::ground(palette.on_glass(), true);
            let tint = Color {
                a: u8::MAX,
                ..ground
            }
            .to_hex();
            let cover = f32::from(ground.a) / 255.0;
            assert!(conf.contains(&format!("{:<24}{tint}\n", "background")));
            assert!(conf.contains(&format!("{:<24}{cover:.3}\n", "background_opacity")));
        }
        assert!(dark.contains("color15 "));
        assert_eq!(dark.lines().filter(|l| l.starts_with("color")).count(), 16);
    }

    #[test]
    fn turning_the_hue_keeps_grey_and_goes_round() {
        let grey = Color::rgb(0x80, 0x80, 0x80);
        assert_eq!(turn_hue(grey, 90.0), grey);
        let red = Color::rgb(0xff, 0x00, 0x00);
        assert_eq!(turn_hue(red, 120.0), Color::rgb(0x00, 0xff, 0x00));
        assert_eq!(turn_hue(red, 360.0), red);
    }

    #[test]
    fn a_users_own_theme_file_is_left_alone() {
        let dir = std::env::temp_dir().join(format!("niwoe-kitty-{}", std::process::id()));
        let path = theme_path(&dir);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "foreground #ffffff\n").unwrap();
        write(&dir, &mode("dark"), LIGHT_PICTURE);
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "foreground #ffffff\n"
        );
        std::fs::remove_file(&path).unwrap();
        write(&dir, &mode("light"), LIGHT_PICTURE);
        assert!(super::super::is_niwoe_generated(
            &std::fs::read_to_string(&path).unwrap()
        ));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
