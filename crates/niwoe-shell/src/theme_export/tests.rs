use std::fs;
use std::path::PathBuf;

use niwoe_config::{Color, ThemeConfig};

use super::*;

fn light_theme() -> ThemeConfig {
    let p = niwoe_tokens::Palette::LIGHT;
    let mut t = ThemeConfig::default();
    let c = &mut t.colors;
    (c.background, c.surface, c.surface_alt) = (p.background, p.surface, p.surface_alt);
    (c.accent, c.accent_alt, c.border) = (p.accent, p.accent_alt, p.border);
    (c.text, c.text_dim) = (p.text, p.text_dim);
    (c.error, c.warning, c.success) = (p.error, p.warning, p.success);
    t
}

fn cursor() -> Cursor<'static> {
    Cursor {
        theme: "Adwaita",
        size: 24,
    }
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "niwoe-theme-export-{name}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn modes() -> Modes {
    Modes {
        dark: ThemeConfig::default(),
        light: light_theme(),
    }
}

#[test]
fn templates_leave_no_placeholder() {
    for theme in [ThemeConfig::default(), light_theme()] {
        for template in [
            gtk::GTK3_TEMPLATE,
            gtk::GTK4_TEMPLATE,
            gtk::LIBADWAITA_TEMPLATE,
        ] {
            let css = gtk::substitute(template, &theme);
            assert!(!css.contains("@@"), "placeholder left in:\n{css}");
        }
    }
}

#[test]
fn gtk_themes_recolour_the_matching_builtin_theme() {
    let dark = gtk::substitute(gtk::GTK3_TEMPLATE, &ThemeConfig::default());
    assert!(dark.contains("Adwaita/gtk-contained-dark.css"));
    assert!(dark.contains("background-color: #0b0f17"));
    let light = gtk::substitute(gtk::GTK3_TEMPLATE, &light_theme());
    assert!(light.contains("Adwaita/gtk-contained.css"));
    let gtk4 = gtk::substitute(gtk::GTK4_TEMPLATE, &light_theme());
    assert!(gtk4.contains("Default/Default-light.css"));
}

/// Adwaita draws inactive windows in its own grey; ours keep the palette.
#[test]
fn inactive_windows_keep_the_palette() {
    let css = gtk::substitute(gtk::GTK3_TEMPLATE, &ThemeConfig::default());
    for selector in [
        ".background:backdrop",
        ".view:backdrop",
        "list:backdrop",
        ".sidebar:backdrop",
        "menubar:backdrop",
    ] {
        assert!(css.contains(selector), "{selector}");
    }
    let gtk4 = gtk::substitute(gtk::GTK4_TEMPLATE, &light_theme());
    assert!(gtk4.contains("listview:backdrop") && gtk4.contains("button:backdrop"));
}

#[test]
fn libadwaita_gets_both_palettes() {
    let css = gtk::libadwaita_css(&modes());
    let (light, dark) = css
        .split_once("@media (prefers-color-scheme: dark)")
        .unwrap();
    assert!(light.contains(":root {\n  --window-bg-color: #e6eaf0;"));
    assert!(dark.contains("    --window-bg-color: #0b0f17;"));
    assert!(dark.contains("    --accent-bg-color: #6ea8ff;"));
    assert!(!css.contains("@@"));
    assert!(is_niwoe_generated(&css));
    let (light, dark) = css.split_once("@media").unwrap();
    for (part, theme) in [(light, &modes().light), (dark, &modes().dark)] {
        let ground = theme.colors.background.to_hex();
        assert!(part.contains(&format!("@define-color window_bg_color {ground};\n")));
        assert!(!part.contains("@define-color border_opacity"));
    }
}

#[test]
fn index_theme_names_niwoe() {
    let s = gtk::index_theme(&ThemeConfig::default(), "Yaru-NIWOE-Dark");
    assert!(s.contains("Name=Yaru-NIWOE-Dark"));
    assert!(s.contains("GtkTheme=Yaru-NIWOE-Dark"));
    assert!(gtk::index_theme(&light_theme(), "Yaru-NIWOE-Light").contains("Name=Yaru-NIWOE-Light"));
}

#[test]
fn gsettings_entries_follow_the_mode() {
    let dark = gsettings::entries(&ThemeConfig::default(), "Yaru-NIWOE-Dark", cursor());
    assert!(dark.contains(&("gtk-theme", "'Yaru-NIWOE-Dark'".to_string())));
    assert!(dark.contains(&("color-scheme", "'prefer-dark'".to_string())));
    assert!(dark.contains(&("accent-color", "'blue'".to_string())));
    assert!(dark.contains(&("cursor-size", "24".to_string())));
    let buttons = "'appmenu:minimize,maximize,close'".to_string();
    assert_eq!(gsettings::window_entries(), [("button-layout", buttons)]);
    let light = gsettings::entries(&light_theme(), "Yaru-NIWOE-Light", cursor());
    assert!(light.contains(&("gtk-theme", "'Yaru-NIWOE-Light'".to_string())));
    assert!(light.contains(&("color-scheme", "'prefer-light'".to_string())));
}

#[test]
fn keyfile_merge_keeps_what_others_stored() {
    let existing = "[org/gnome/desktop/interface]\n\
                    gtk-theme='Adwaita'\n\
                    clock-format='24h'\n\
                    \n\
                    [org/gtk/settings/file-chooser]\n\
                    sort-directories-first=true\n";
    let entries = [
        ("gtk-theme", "'NIWOE'".to_string()),
        ("font-name", "'Inter 10'".to_string()),
    ];
    let merged = gsettings::merge(existing, gsettings::GROUP, &entries);
    assert_eq!(
        merged,
        "[org/gnome/desktop/interface]\n\
         gtk-theme='NIWOE'\n\
         font-name='Inter 10'\n\
         clock-format='24h'\n\
         \n\
         [org/gtk/settings/file-chooser]\n\
         sort-directories-first=true\n"
    );
    // Merging again changes nothing.
    assert_eq!(
        gsettings::merge(&merged, gsettings::GROUP, &entries),
        merged
    );
    // Without the group it is added at the end.
    let fresh = gsettings::merge("[a/b]\nx=1\n", gsettings::GROUP, &entries);
    assert!(fresh
        .ends_with("\n\n[org/gnome/desktop/interface]\ngtk-theme='NIWOE'\nfont-name='Inter 10'\n"));
}

#[test]
fn accent_names_by_hue() {
    use palette::accent_name;
    assert_eq!(accent_name(Color::rgb(0x6e, 0xa8, 0xff)), "blue");
    assert_eq!(accent_name(Color::rgb(0x1f, 0x5f, 0xd1)), "blue");
    assert_eq!(accent_name(Color::rgb(0x3a, 0x94, 0x4a)), "green");
    assert_eq!(accent_name(Color::rgb(0x21, 0x90, 0xa4)), "teal");
    assert_eq!(accent_name(Color::rgb(0xe0, 0x1b, 0x24)), "red");
    assert_eq!(accent_name(Color::rgb(0x80, 0x84, 0x88)), "slate");
}

#[test]
fn qt_schemes_have_one_colour_per_palette_role() {
    for (version, roles) in [(qt::Version::Qt5, 21), (qt::Version::Qt6, 22)] {
        let scheme = qt::color_scheme(&ThemeConfig::default(), version);
        for key in ["active_colors=", "disabled_colors=", "inactive_colors="] {
            let line = scheme.lines().find(|l| l.starts_with(key)).unwrap();
            assert_eq!(line.split(", ").count(), roles, "{version:?} {key}");
        }
    }
}

#[test]
fn qt_settings_name_scheme_icons_and_font() {
    let s = qt::settings(
        &ThemeConfig::default(),
        qt::Version::Qt6,
        "/c/qt6ct/colors/NIWOE.conf",
    );
    assert!(s.contains("color_scheme_path=/c/qt6ct/colors/NIWOE.conf\n"));
    assert!(s.contains("custom_palette=true\n"));
    assert!(s.contains("standard_dialogs=xdgdesktopportal\n"));
    assert!(s.contains("general=\"Inter,10,-1,5,400,"));
    assert!(is_niwoe_generated(&s));
    assert_eq!(qt::split_font("Inter 11"), ("Inter", 11));
    assert_eq!(qt::split_font("Noto Sans 10"), ("Noto Sans", 10));
    assert_eq!(qt::split_font("Inter"), ("Inter", 11));
}

#[test]
fn kdeglobals_carries_the_palette() {
    let s = kde::kdeglobals(&ThemeConfig::default());
    assert!(s.contains("[Colors:Window]"));
    assert!(s.contains("ColorScheme=NiwoeDark"));
    assert!(s.contains("BackgroundNormal=16,22,36")); // surface #101624
    assert!(kde::kdeglobals(&light_theme()).contains("ColorScheme=NiwoeLight"));
    assert_eq!(kde::triplet(Color::rgb(0x20, 0x25, 0x2b)), "32,37,43");
}

#[test]
fn breeze_follows_the_mode() {
    let mut dark = ThemeConfig::default();
    dark.icons.theme = "breeze".to_string();
    assert_eq!(palette::app_icon_theme(&dark), "breeze-dark");
    let mut light = light_theme();
    light.icons.theme = "breeze".to_string();
    assert_eq!(palette::app_icon_theme(&light), "breeze");
    let mut custom = ThemeConfig::default();
    custom.icons.theme = "Adwaita".to_string();
    assert_eq!(palette::app_icon_theme(&custom), "Adwaita");
}

#[test]
fn the_users_gtk4_css_stays_untouched() {
    let dir = temp_dir("gtk4");
    let config = dir.join("config");
    let data = dir.join("data");
    let user_css = config.join("gtk-4.0/gtk.css");
    fs::create_dir_all(user_css.parent().unwrap()).unwrap();
    fs::write(&user_css, "window { color: red; }\n").unwrap();
    // A single theme from an earlier version is replaced by both modes.
    let old = data.join("themes/NIWOE");
    fs::create_dir_all(&old).unwrap();
    fs::write(
        old.join("index.theme"),
        gtk::index_theme(&light_theme(), "NIWOE"),
    )
    .unwrap();
    gtk::write(&config, &data, &modes(), "");
    assert_eq!(
        fs::read_to_string(&user_css).unwrap(),
        "window { color: red; }\n"
    );
    assert!(data
        .join("themes/Yaru-NIWOE-Dark/gtk-3.0/gtk.css")
        .is_file());
    assert!(data
        .join("themes/Yaru-NIWOE-Light/gtk-4.0/gtk.css")
        .is_file());
    assert!(!old.exists());

    // Without the user's file NIWOE writes its own.
    fs::remove_file(&user_css).unwrap();
    gtk::write(&config, &data, &modes(), "");
    let css = fs::read_to_string(&user_css).unwrap();
    assert!(css.contains("--window-bg-color: #e6eaf0;"));
    fs::remove_dir_all(dir).unwrap();
}

/// GTK loads a theme again only under another name (Firefox kept the old
/// colours when only the world changed, seen on 31.12.2026).
#[test]
fn new_colours_in_the_same_mode_get_another_name() {
    let dir = temp_dir("turns");
    let (config, data) = (dir.join("config"), dir.join("data"));
    let mut modes = modes();
    let switch = |modes: &Modes| {
        let in_use = gsettings::gtk_theme(&config);
        let names = gtk::write(&config, &data, modes, &in_use);
        gsettings::write(&config, &modes.dark, names.dark, cursor());
        let css = data.join("themes").join(names.dark).join("gtk-3.0/gtk.css");
        let wanted = gtk::substitute(gtk::GTK3_TEMPLATE, &modes.dark);
        assert_eq!(fs::read_to_string(css).unwrap(), wanted);
        gsettings::gtk_theme(&config)
    };
    assert_eq!(switch(&modes), "Yaru-NIWOE-Dark");
    assert_eq!(
        switch(&modes),
        "Yaru-NIWOE-Dark",
        "nothing new, nothing reloads"
    );
    modes.dark.colors.background = Color::rgb(0x20, 0x10, 0x10);
    assert_eq!(switch(&modes), "Yaru-NIWOE-Dark-2");
    assert_eq!(switch(&modes), "Yaru-NIWOE-Dark-2");
    modes.dark.colors.background = Color::rgb(0x10, 0x20, 0x10);
    assert_eq!(switch(&modes), "Yaru-NIWOE-Dark");
    fs::remove_dir_all(dir).unwrap();
}

/// Programs find our signs before those of the icon theme, in both modes.
#[test]
fn window_buttons_show_our_signs_everywhere() {
    let dir = temp_dir("signs");
    signs::write(&dir, &modes());
    for theme in ["breeze", "breeze-dark"] {
        for name in ["minimize", "maximize", "restore", "close"] {
            // Sharp screens have folders of their own.
            for size in ["16", "16@2x", "24@3x"] {
                let file = format!("icons/{theme}/actions/{size}/window-{name}-symbolic.svg");
                let svg = fs::read_to_string(dir.join(file)).unwrap();
                assert!(svg.contains("<path") && is_niwoe_generated(&svg));
            }
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn readable_on_picks_the_contrasting_role() {
    use niwoe_tokens::Palette;
    assert_eq!(
        palette::readable_on(Color::rgb(0xff, 0xff, 0xff)),
        Palette::TEXT_ON_LIGHT
    );
    assert_eq!(
        palette::readable_on(Color::rgb(0x10, 0x10, 0x10)),
        Palette::TEXT_ON_DARK
    );
    // DESIGN.md, "Schrift auf Akzent": dark on the dark mode's accent,
    // white on the light mode's (and on its error, warning and success).
    assert_eq!(
        palette::readable_on(Palette::DARK.accent),
        Palette::TEXT_ON_LIGHT
    );
    for bg in [
        Palette::LIGHT.accent,
        Palette::LIGHT.error,
        Palette::LIGHT.warning,
        Palette::LIGHT.success,
    ] {
        let fg = palette::readable_on(bg);
        assert_eq!(fg, Palette::TEXT_ON_DARK);
        assert!(niwoe_tokens::contrast_ratio(fg, bg) >= 4.5);
    }
}

#[test]
fn backup_is_one_time_and_skips_generated_files() {
    let dir = temp_dir("backup");
    let user = dir.join("qt6ct.conf");
    fs::write(&user, "[Appearance]\nstyle=Breeze\n").unwrap();
    write_file(&user, "; Generated by NIWOE\n");
    let backup = dir.join("qt6ct.conf.bak");
    assert_eq!(
        fs::read_to_string(&backup).unwrap(),
        "[Appearance]\nstyle=Breeze\n"
    );
    // A later user edit does not replace the first backup.
    fs::write(&user, "[Appearance]\nstyle=Kvantum\n").unwrap();
    write_file(&user, "; Generated by NIWOE\n");
    assert_eq!(
        fs::read_to_string(&backup).unwrap(),
        "[Appearance]\nstyle=Breeze\n"
    );
    // NIWOE's own file gets no backup.
    let ours = dir.join("kdeglobals");
    fs::write(
        &ours,
        "# Generated by NIWOE (theme_export). Managed file.\n",
    )
    .unwrap();
    write_file(&ours, "# Generated by NIWOE (theme_export). New.\n");
    assert!(!dir.join("kdeglobals.bak").exists());
    assert!(!dir.join("kdeglobals.niwoe-tmp").exists());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn programs_get_larger_text_and_high_contrast() {
    let mut theme = ThemeConfig::default();
    let has = |theme: &ThemeConfig, key: &str, value: &str| {
        gsettings::entries(theme, "Yaru-NIWOE-Dark", cursor())
            .iter()
            .any(|e| e.0 == key && e.1 == value)
    };
    assert!(has(&theme, "text-scaling-factor", "1.0"));
    let css = |theme: &ThemeConfig| {
        gtk::libadwaita_css(&Modes {
            dark: theme.clone(),
            light: theme.clone(),
        })
    };
    assert!(!css(&theme).contains("--dim-opacity"));
    assert!(qt::qt5_font(&theme).contains(",10,"));
    niwoe_config::Access {
        high_contrast: true,
        text_percent: 125,
    }
    .apply_to(&mut theme);
    assert!(has(&theme, "text-scaling-factor", "1.25"));
    assert_eq!(css(&theme).matches("--dim-opacity: 90%;").count(), 2);
    assert!(qt::qt5_font(&theme).contains(",12.5,"));
}
