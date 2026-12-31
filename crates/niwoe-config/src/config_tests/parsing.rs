#[test]
fn panel_pinned_apps_parse_from_toml() {
    let path = unique_test_path("panel-pinned.toml");
    write(
        &path,
        r#"
[panel]
pinned = [
  { label = "Term", program = "kitty", icon = "utilities-terminal" },
  { label = "Web", program = "firefox" },
]
"#,
    );
    let config = NiwoeConfig::load_from(&path).expect("valid config");
    let pinned = config.panel.pinned.expect("chosen");
    assert_eq!(pinned.len(), 2);
    assert_eq!(pinned[0].label, "Term");
    assert_eq!(pinned[0].program, "kitty");
    assert_eq!(
        pinned[0].icon.as_deref(),
        Some("utilities-terminal")
    );
    assert_eq!(pinned[1].label, "Web");
    assert_eq!(pinned[1].program, "firefox");
    assert!(pinned[1].icon.is_none());
}

#[test]
fn panel_section_missing_gives_empty_pinned() {
    let path = unique_test_path("panel-missing.toml");
    write(&path, "[general]\ntheme = \"default\"\n");
    let config = NiwoeConfig::load_from(&path).expect("valid config");
    assert!(config.panel.pinned.is_none());
}

#[test]
fn pinned_programs_come_back_with_their_arguments_and_none_stays_none() {
    let path = unique_test_path("panel-round.toml");
    let app = |program: &str, args: &[&str]| crate::PinnedAppConfig {
        label: program.into(),
        program: program.into(),
        args: args.iter().map(|arg| arg.to_string()).collect(),
        icon: None,
    };
    let apps = [
        app("kitty", &[]),
        app("flatpak", &["run", "org.example.App"]),
    ];
    for apps in [&apps[..], &[]] {
        write(&path, &super::pinned_section(apps));
        let pinned = NiwoeConfig::load_from(&path).unwrap().panel.pinned.unwrap();
        assert_eq!(pinned.len(), apps.len());
        for (read, written) in pinned.iter().zip(apps) {
            assert_eq!(read.program, written.program);
            assert_eq!(read.args, written.args);
        }
    }
}

#[test]
fn the_layout_is_read_and_floating_without_one() {
    let path = unique_test_path("layout.toml");
    for (text, layout) in [
        ("[general]\nlayout = \"compact\"\n", crate::DesktopLayout::Compact),
        ("[general]\nlayout = \"compact-free\"\n", crate::DesktopLayout::CompactFree),
        ("[general]\n", crate::DesktopLayout::Floating),
    ] {
        write(&path, text);
        assert_eq!(NiwoeConfig::load_from(&path).unwrap().general.layout, layout);
    }
}

#[test]
fn panel_pinned_unknown_field_returns_error() {
    let path = unique_test_path("panel-unknown.toml");
    write(
        &path,
        "[panel]\npinned = [{ label = \"X\", program = \"x\", bogus = true }]\n",
    );
    assert!(NiwoeConfig::load_from(&path).is_err());
}

#[test]
fn missing_file_uses_defaults() {
    let path = unique_test_path("missing.toml");
    let config = NiwoeConfig::load_or_default_from_path(&path);
    assert_eq!(config.general.theme, "dark");
    assert!(config.cursor.is_none());
    assert!(config.wallpaper.is_none());
}

#[test]
fn valid_toml_parses_general_cursor_and_wallpaper() {
    let path = unique_test_path("valid.toml");
    write(
        &path,
        r#"
[general]
theme = "catppuccin-mocha"

[cursor]
# Cursor-Theme aus /usr/share/icons/<Theme>/cursors/
# Fallback-Stack: <theme> -> Adwaita -> default -> embedded
theme = "Vanilla-DMZ"
size = 24

[wallpaper]
path = "/tmp/wall.png"
mode = "fill"
"#,
    );

    let config = NiwoeConfig::load_from(&path).expect("valid config");
    assert_eq!(config.general.theme, "catppuccin-mocha");
    let cursor = config.cursor.expect("cursor section");
    assert_eq!(cursor.theme, "Vanilla-DMZ");
    assert_eq!(cursor.size, 24);
    let wallpaper = config.wallpaper.expect("wallpaper section");
    assert_eq!(wallpaper.path, "/tmp/wall.png");
    assert_eq!(wallpaper.mode, WallpaperMode::Fill);
}

#[test]
fn invalid_toml_falls_back_to_defaults() {
    let path = unique_test_path("invalid.toml");
    write(&path, r#"[general theme = "broken""#);
    let config = NiwoeConfig::load_or_default_from_path(&path);
    assert_eq!(config.general.theme, "dark");
    assert!(config.cursor.is_none());
    assert!(config.wallpaper.is_none());
}

#[test]
fn cursor_and_wallpaper_modes_parse() {
    let path = unique_test_path("cursor-wallpaper.toml");
    write(
        &path,
        r#"
[cursor]
# Cursor-Theme aus /usr/share/icons/<Theme>/cursors/
# Fallback-Stack: <theme> -> Adwaita -> default -> embedded
theme = "Vanilla-DMZ"
size = 32

[wallpaper]
path = "~/wallpapers/space.png"
mode = "fit"
"#,
    );
    let config = NiwoeConfig::load_from(&path).expect("valid config");
    let cursor = config.cursor.expect("cursor");
    assert_eq!(cursor.theme, "Vanilla-DMZ");
    assert_eq!(cursor.size, 32);
    let wallpaper = config.wallpaper.expect("wallpaper");
    assert_eq!(wallpaper.path, "~/wallpapers/space.png");
    assert_eq!(wallpaper.mode, WallpaperMode::Fit);
}

#[test]
fn reload_from_path_with_valid_file_updates_all_sections() {
    let path = unique_test_path("reload-valid.toml");
    write(
        &path,
        r#"
[general]
theme = "catppuccin-mocha"

[cursor]
# Cursor-Theme aus /usr/share/icons/<Theme>/cursors/
# Fallback-Stack: <theme> -> Adwaita -> default -> embedded
theme = "Vanilla-DMZ"
size = 28

[wallpaper]
path = ""
mode = "tile"
"#,
    );

    let mut config = NiwoeConfig::default();
    config.reload_from_path(&path).expect("reload valid");
    assert_eq!(config.general.theme, "catppuccin-mocha");
    let cursor = config.cursor.expect("cursor");
    assert_eq!(cursor.theme, "Vanilla-DMZ");
    assert_eq!(cursor.size, 28);
    let wallpaper = config.wallpaper.expect("wallpaper");
    assert_eq!(wallpaper.path, "");
    assert_eq!(wallpaper.mode, WallpaperMode::Tile);
}

#[test]
fn reload_from_path_with_invalid_file_returns_error_and_preserves_old_config() {
    let path = unique_test_path("reload-invalid.toml");
    write(&path, r#"[general theme = "broken""#);

    let mut config = NiwoeConfig::default();
    config.general.theme = "old-theme".to_string();
    config.cursor = Some(super::CursorConfig {
        theme: "old-cursor".to_string(),
        size: 31,
    });

    let result = config.reload_from_path(&path);
    assert!(result.is_err());
    assert_eq!(config.general.theme, "old-theme");
    let cursor = config.cursor.expect("cursor preserved");
    assert_eq!(cursor.theme, "old-cursor");
    assert_eq!(cursor.size, 31);
}

#[test]
fn set_cursor_in_toml_replaces_existing_section_and_round_trips() {
    let raw = r#"[general]
theme = "niwoe"

[cursor]
theme = "Old"
size = 24

[wallpaper]
path = "/tmp/bg.png"
mode = "fill"
"#;
    let updated = super::set_cursor_in_toml(raw, "Breeze_Light", 48);

    // The old cursor values are gone, the new ones present, and unrelated
    // sections survive.
    assert!(!updated.contains("size = 24"));
    assert!(updated.contains("theme = \"Breeze_Light\""));
    assert!(updated.contains("size = 48"));
    assert!(updated.contains("[wallpaper]"));

    let path = unique_test_path("set-cursor.toml");
    write(&path, &updated);
    let config = NiwoeConfig::load_from(&path).expect("round-trips");
    let cursor = config.cursor.expect("cursor section");
    assert_eq!(cursor.theme, "Breeze_Light");
    assert_eq!(cursor.size, 48);
    assert_eq!(config.general.theme, "niwoe");
}

#[test]
fn set_cursor_in_toml_appends_when_absent() {
    let updated = super::set_cursor_in_toml("[general]\ntheme = \"default\"\n", "X", 32);
    assert!(updated.contains("[cursor]"));
    assert!(updated.contains("size = 32"));

    let path = unique_test_path("append-cursor.toml");
    write(&path, &updated);
    let config = NiwoeConfig::load_from(&path).expect("round-trips");
    assert_eq!(config.cursor.expect("cursor").size, 32);
}

#[test]
fn set_idle_timeout_replaces_existing_key_and_round_trips() {
    let raw = "[general]\ntheme = \"default\"\nidle_timeout_secs = 60\n";
    let updated = super::set_idle_timeout_in_toml(raw, Some(600));
    assert!(!updated.contains("= 60\n"));
    assert!(updated.contains("idle_timeout_secs = 600"));

    let path = unique_test_path("idle-replace.toml");
    write(&path, &updated);
    let config = NiwoeConfig::load_from(&path).expect("round-trips");
    assert_eq!(config.general.idle_timeout_secs, Some(600));
    assert_eq!(config.general.theme, "default");
}

#[test]
fn set_idle_timeout_inserts_into_existing_general_section() {
    let updated = super::set_idle_timeout_in_toml("[general]\ntheme = \"x\"\n", Some(300));
    assert!(updated.contains("idle_timeout_secs = 300"));

    let path = unique_test_path("idle-insert.toml");
    write(&path, &updated);
    let config = NiwoeConfig::load_from(&path).expect("round-trips");
    assert_eq!(config.general.idle_timeout_secs, Some(300));
}

#[test]
fn set_idle_timeout_appends_general_when_absent() {
    let updated = super::set_idle_timeout_in_toml("", Some(120));
    assert!(updated.contains("[general]"));
    assert!(updated.contains("idle_timeout_secs = 120"));

    let path = unique_test_path("idle-append.toml");
    write(&path, &updated);
    let config = NiwoeConfig::load_from(&path).expect("round-trips");
    assert_eq!(config.general.idle_timeout_secs, Some(120));
}

/// The first login writes `[general]` with other keys: the screen must still
/// lock by itself from then on.
#[test]
fn a_missing_idle_timeout_keeps_the_default() {
    for raw in ["", "[general]\nlayout = \"floating\"\n"] {
        let toml: super::NiwoeToml = toml::from_str(raw).unwrap();
        assert_eq!(toml.general.idle_timeout_secs, Some(300), "{raw:?}");
        assert!(toml.general.lock_on_idle);
    }
}

#[test]
fn set_idle_timeout_none_writes_zero_and_reads_back_off() {
    let raw = "[general]\ntheme = \"default\"\nidle_timeout_secs = 60\n";
    let updated = super::set_idle_timeout_in_toml(raw, None);
    assert!(updated.contains("idle_timeout_secs = 0"));
    assert!(updated.contains("theme = \"default\""));

    let path = unique_test_path("idle-remove.toml");
    write(&path, &updated);
    let config = NiwoeConfig::load_from(&path).expect("round-trips");
    assert_eq!(config.general.idle_timeout_secs, None);
}

#[test]
fn idle_off_survives_without_a_general_section() {
    let updated = super::set_idle_timeout_in_toml("[cursor]\nsize = 24\n", None);
    let path = unique_test_path("idle-off-no-general.toml");
    write(&path, &updated);
    let config = NiwoeConfig::load_from(&path).expect("round-trips");
    assert_eq!(config.general.idle_timeout_secs, None);
}

#[test]
fn reload_from_path_with_missing_file_resets_to_defaults() {
    let path = unique_test_path("reload-missing.toml");
    let mut config = NiwoeConfig::default();
    config.general.theme = "custom".to_string();
    config.cursor = Some(super::CursorConfig {
        theme: "custom-cursor".to_string(),
        size: 33,
    });

    config.reload_from_path(&path).expect("reload missing");
    assert_eq!(config.general.theme, "dark");
    assert!(config.cursor.is_none());
    assert!(config.wallpaper.is_none());
}

#[test]
fn old_keybinds_section_is_ignored() {
    // Keys belong to niri now; configs from the old compositor still load.
    let path = unique_test_path("keybinds.toml");
    write(
        &path,
        r#"
[general]
theme = "niwoe"

[keybinds]
"Super+NotARealKey" = "toggle-tiling"
"#,
    );
    let config = NiwoeConfig::load_from(&path).expect("old keybinds are ignored");
    assert_eq!(config.general.theme, "niwoe");
}

#[test]
fn lock_on_idle_is_on_unless_turned_off() {
    let config = NiwoeConfig::parse("[general]\ntheme = \"dark\"\n").expect("parses");
    assert!(config.general.lock_on_idle);
    let config = NiwoeConfig::parse("[general]\nlock_on_idle = false\n").expect("parses");
    assert!(!config.general.lock_on_idle);
}

#[test]
fn set_lock_on_idle_replaces_inserts_and_round_trips() {
    let raw = "[general]\ntheme = \"x\"\nlock_on_idle = true\n";
    let off = super::set_lock_on_idle_in_toml(raw, false);
    assert!(off.contains("lock_on_idle = false"));
    assert!(!off.contains("lock_on_idle = true"));
    assert!(!NiwoeConfig::parse(&off).expect("parses").general.lock_on_idle);
    let on = super::set_lock_on_idle_in_toml(&off, true);
    assert!(NiwoeConfig::parse(&on).expect("parses").general.lock_on_idle);
    let fresh = super::set_lock_on_idle_in_toml("[cursor]\nsize = 24\n", false);
    assert!(fresh.starts_with("[cursor]\nsize = 24\n"));
    assert!(!NiwoeConfig::parse(&fresh).expect("parses").general.lock_on_idle);
}

#[test]
fn the_wallpaper_stays_off_the_login_unless_turned_on() {
    let config = NiwoeConfig::parse("[general]\ntheme = \"dark\"\n").expect("parses");
    assert!(!config.general.wallpaper_on_login);
    let on = super::set_general_key_in_toml("[general]\ntheme = \"x\"\n", "wallpaper_on_login", "true");
    assert!(NiwoeConfig::parse(&on).expect("parses").general.wallpaper_on_login);
}

#[test]
fn the_language_is_the_systems_until_chosen_and_round_trips() {
    let language = |raw: &str| NiwoeConfig::parse(raw).expect("parses").general.language;
    assert_eq!(language("[general]\ntheme = \"dark\"\n"), None);
    let english = super::set_language_in_toml("[general]\ntheme = \"dark\"\n", Some("en"));
    assert_eq!(language(&english).as_deref(), Some("en"));
    let system = super::set_language_in_toml(&english, None);
    assert_eq!(language(&system), None);
    assert!(system.contains("theme = \"dark\""));
}

#[test]
fn the_computer_suspends_by_itself_only_when_asked_to() {
    let after = |raw: &str| {
        let config = NiwoeConfig::parse(raw).expect("parses");
        config.general.suspend_after_secs
    };
    assert_eq!(after(""), None);
    assert_eq!(after("[general]\nsuspend_after_secs = 0\n"), None);
    assert_eq!(after("[general]\nsuspend_after_secs = 1800\n"), Some(1800));
    let raw = "[general]\ntheme = \"dark\"\n";
    let written = super::set_general_key_in_toml(raw, "suspend_after_secs", "3600");
    assert_eq!(after(&written), Some(3600));
}
