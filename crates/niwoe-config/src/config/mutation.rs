fn names_layout(raw: &str) -> bool {
    toml::from_str::<toml::Table>(raw).map_or(true, |table| {
        let general = table.get("general");
        general.is_some_and(|general| general.get("layout").is_some())
    })
}

impl NiwoeConfig {
    /// Write (or update) only the theme key in the config file without
    /// touching any other settings the user may have made.
    pub fn save_theme(name: &str) {
        let config_path = config_directory().join("config.toml");
        let raw = if config_path.exists() {
            fs::read_to_string(&config_path).unwrap_or_default()
        } else {
            String::new()
        };

        let new_line = format!("theme = \"{}\"", name);
        let nl = '\n';

        // If the file already contains a `theme = ...` line inside
        // `[general]`, replace it in-place; otherwise append a
        // `[general]` section.
        let updated = if let Some(pos) = find_theme_line(&raw) {
            // Reconstruct with the theme line replaced.
            let mut out = String::new();
            for (i, l) in raw.lines().enumerate() {
                if i == pos {
                    out.push_str(&new_line);
                } else {
                    out.push_str(l);
                }
                out.push(nl);
            }
            out
        } else if has_general_section(&raw) {
            // Section exists but no theme key yet — insert after [general].
            let mut out = String::new();
            let mut inserted = false;
            for line in raw.lines() {
                out.push_str(line);
                out.push(nl);
                if !inserted && line.trim() == "[general]" {
                    out.push_str(&new_line);
                    out.push(nl);
                    inserted = true;
                }
            }
            out
        } else {
            // No [general] section at all — append it.
            let mut out = raw.clone();
            if !out.ends_with(nl) && !out.is_empty() {
                out.push(nl);
            }
            out.push_str("\n[general]\n");
            out.push_str(&new_line);
            out.push(nl);
            out
        };

        if let Some(parent) = config_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Err(e) = write_atomic(&config_path, updated.as_bytes()) {
            warn!("Failed to write theme to config: {}", e);
        } else {
            info!("Saved theme {:?} to {:?}", name, config_path);
        }
    }
    /// Write (or update) the [wallpaper] section in config.toml.
    /// Pass an empty `path` to remove the wallpaper section entirely.
    pub fn save_wallpaper(path: &str, mode: WallpaperMode) {
        let config_path = config_directory().join("config.toml");
        let raw = if config_path.exists() {
            fs::read_to_string(&config_path).unwrap_or_default()
        } else {
            String::new()
        };

        let stripped = strip_toml_section(&raw, "wallpaper");
        let updated = if path.is_empty() {
            stripped
        } else {
            let mut out = stripped;
            if !out.ends_with('\n') && !out.is_empty() {
                out.push('\n');
            }
            out.push_str("\n[wallpaper]\n");
            out.push_str(&format!("path = {:?}\n", path));
            out.push_str(&format!("mode = \"{}\"\n", mode));
            out
        };

        if let Some(parent) = config_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Err(e) = write_atomic(&config_path, updated.as_bytes()) {
            warn!("Failed to write wallpaper to config: {}", e);
        } else {
            info!(
                "Saved wallpaper {:?} mode={} to {:?}",
                path, mode, config_path
            );
        }
    }

    /// Write (or update) the [cursor] section in config.toml. Both the theme
    /// and the size are persisted together so the section round-trips cleanly;
    /// the caller passes the full desired cursor state.
    pub fn save_cursor(theme: &str, size: u32) {
        let config_path = config_directory().join("config.toml");
        let raw = if config_path.exists() {
            fs::read_to_string(&config_path).unwrap_or_default()
        } else {
            String::new()
        };

        let out = set_cursor_in_toml(&raw, theme, size);

        if let Some(parent) = config_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Err(e) = write_atomic(&config_path, out.as_bytes()) {
            warn!("Failed to write cursor to config: {}", e);
        } else {
            info!(
                "Saved cursor theme={:?} size={} to {:?}",
                theme, size, config_path
            );
        }
    }

    /// Write (or update) the `idle_timeout_secs` key in the [general] section.
    /// Pass `None` to disable idle blanking (stored as `0`). The shell
    /// applies it by restarting swayidle.
    pub fn save_idle_timeout(secs: Option<u64>) {
        Self::rewrite_config("idle_timeout_secs", |raw| {
            set_idle_timeout_in_toml(raw, secs)
        });
    }

    /// Write (or update) the `lock_on_idle` key in the [general] section.
    /// The shell applies it by restarting swayidle.
    pub fn save_lock_on_idle(lock: bool) {
        Self::rewrite_config("lock_on_idle", |raw| set_lock_on_idle_in_toml(raw, lock));
    }

    /// Write (or update) the `suspend_after_secs` key in the [general]
    /// section; `None` is stored as `0`.
    pub fn save_suspend_after(secs: Option<u64>) {
        let secs = secs.unwrap_or(0).to_string();
        Self::rewrite_config("suspend_after_secs", |raw| {
            set_general_key_in_toml(raw, "suspend_after_secs", &secs)
        });
    }

    /// Write (or update) the `clipboard_history` key in the [general]
    /// section.
    pub fn save_clipboard_history(on: bool) {
        Self::rewrite_config("clipboard_history", |raw| {
            set_general_key_in_toml(raw, "clipboard_history", if on { "true" } else { "false" })
        });
    }

    /// Write (or update) the `high_contrast` key in the [general] section.
    pub fn save_high_contrast(on: bool) {
        Self::rewrite_config("high_contrast", |raw| {
            set_general_key_in_toml(raw, "high_contrast", if on { "true" } else { "false" })
        });
    }

    /// Write (or update) the `text_size` key (percent) in the [general]
    /// section.
    pub fn save_text_size(percent: u32) {
        Self::rewrite_config("text_size", |raw| {
            set_general_key_in_toml(raw, "text_size", &percent.to_string())
        });
    }

    /// Whether a layout is in the user's config.toml at all. A file that
    /// cannot be read counts as chosen: nothing is written over it.
    pub fn layout_chosen() -> bool {
        match fs::read_to_string(config_directory().join("config.toml")) {
            Ok(raw) => names_layout(&raw),
            Err(error) => error.kind() != std::io::ErrorKind::NotFound,
        }
    }

    /// Write (or update) the `layout` key in the [general] section.
    pub fn save_layout(layout: crate::DesktopLayout) {
        Self::rewrite_config("layout", |raw| {
            set_general_key_in_toml(raw, "layout", &format!("{:?}", layout.key()))
        });
    }

    /// Write (or update) the `side_by_side` key in the [general] section.
    pub fn save_side_by_side(on: bool) {
        let word = if on { "true" } else { "false" };
        Self::rewrite_config("side_by_side", |raw| {
            set_general_key_in_toml(raw, "side_by_side", word)
        });
    }

    /// Write (or update) the `displays` key in the [general] section.
    pub fn save_display_use(display_use: crate::DisplayUse) {
        Self::rewrite_config("displays", |raw| {
            set_general_key_in_toml(raw, "displays", &format!("{:?}", display_use.key()))
        });
    }

    /// Write (or update) both keys of the clock in the [general] section.
    pub fn save_clock(clock: crate::ClockStyle) {
        Self::rewrite_config("clock", |raw| {
            let twelve = if clock.twelve_hours { "true" } else { "false" };
            let raw = set_general_key_in_toml(raw, "twelve_hours", twelve);
            let date = format!("{:?}", clock.panel_date.key());
            set_general_key_in_toml(&raw, "panel_date", &date)
        });
    }

    /// Write (or update) the keys of the weather in the [general] section.
    pub fn save_weather(weather: &crate::Weather) {
        Self::rewrite_config("weather", |raw| Self::with_weather(raw, weather));
    }

    pub(crate) fn with_weather(raw: &str, weather: &crate::Weather) -> String {
        let on = if weather.on { "true" } else { "false" };
        let mut out = set_general_key_in_toml(raw, "weather", on);
        if let Some(place) = &weather.place {
            let name = toml::Value::String(place.name.clone()).to_string();
            for (key, value) in [
                ("weather_place", name),
                ("weather_north", place.north.to_string()),
                ("weather_east", place.east.to_string()),
            ] {
                out = set_general_key_in_toml(&out, key, &value);
            }
        }
        out
    }

    /// Write (or update) the `language` key in the [general] section; `""`
    /// follows the system's locale.
    pub fn save_language(code: Option<&'static str>) {
        Self::rewrite_config("language", |raw| set_language_in_toml(raw, code));
    }

    /// Speak the configured language and write times as chosen, in this
    /// process from now on.
    pub fn apply(&self) {
        niwoe_i18n::init(self.general.language.as_deref());
        niwoe_sys::local_time::set_twelve_hours(self.general.clock.twelve_hours);
    }

    /// Write (or update) the `wallpaper_on_login` key in the [general]
    /// section: whether the login shows the user's own wallpaper.
    pub fn save_wallpaper_on_login(show: bool) {
        Self::rewrite_config("wallpaper_on_login", |raw| {
            set_general_key_in_toml(raw, "wallpaper_on_login", if show { "true" } else { "false" })
        });
    }

    /// Read config.toml (empty when missing), transform it and write it back
    /// atomically; `what` names the change in the log.
    fn rewrite_config(what: &str, transform: impl FnOnce(&str) -> String) {
        let config_path = config_directory().join("config.toml");
        let raw = if config_path.exists() {
            fs::read_to_string(&config_path).unwrap_or_default()
        } else {
            String::new()
        };

        let out = transform(&raw);

        if let Some(parent) = config_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Err(e) = write_atomic(&config_path, out.as_bytes()) {
            warn!("Failed to write {} to config: {}", what, e);
        } else {
            info!("Saved {} to {:?}", what, config_path);
        }
    }

    /// Write (or update) the [panel] section in config.toml with the current pinned apps.
    pub fn save_pinned_apps(apps: &[PinnedAppConfig]) {
        let config_path = config_directory().join("config.toml");
        let raw = if config_path.exists() {
            fs::read_to_string(&config_path).unwrap_or_default()
        } else {
            String::new()
        };

        let stripped = strip_toml_section(&raw, "panel");
        let mut out = stripped;
        if !out.ends_with('\n') && !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&pinned_section(apps));

        if let Some(parent) = config_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Err(e) = write_atomic(&config_path, out.as_bytes()) {
            warn!("Failed to write pinned apps to config: {}", e);
        } else {
            info!("Saved {} pinned app(s) to {:?}", apps.len(), config_path);
        }
    }

    /// Mark one output as primary in config.toml while preserving the rest of
    /// each output section.
    pub fn save_primary_output(output_name: &str) {
        let output_name = output_name.trim();
        if output_name.is_empty() {
            warn!("Refusing to save empty primary output name");
            return;
        }

        let config_path = config_directory().join("config.toml");
        let raw = if config_path.exists() {
            fs::read_to_string(&config_path).unwrap_or_default()
        } else {
            String::new()
        };
        let updated = set_primary_output_in_toml(&raw, output_name);

        if let Some(parent) = config_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Err(e) = write_atomic(&config_path, updated.as_bytes()) {
            warn!("Failed to write primary output to config: {}", e);
        } else {
            info!(
                "Saved primary output {:?} to {:?}",
                output_name, config_path
            );
        }
    }

    /// Set the configured mode for one output while preserving the rest of the file.
    pub fn save_output_mode(
        output_name: &str,
        width: i32,
        height: i32,
        refresh_millihz: Option<i32>,
    ) {
        let output_name = output_name.trim();
        if output_name.is_empty() || width <= 0 || height <= 0 {
            warn!(
                "Refusing to save invalid output mode: output={:?} width={} height={}",
                output_name, width, height
            );
            return;
        }

        let config_path = config_directory().join("config.toml");
        let raw = if config_path.exists() {
            fs::read_to_string(&config_path).unwrap_or_default()
        } else {
            String::new()
        };
        let updated = set_output_mode_in_toml(&raw, output_name, width, height, refresh_millihz);

        if let Some(parent) = config_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Err(e) = write_atomic(&config_path, updated.as_bytes()) {
            warn!("Failed to write output mode to config: {}", e);
        } else {
            info!(
                "Saved output mode {}x{}@{:?} for {:?} to {:?}",
                width, height, refresh_millihz, output_name, config_path
            );
        }
    }

    /// Set the `scale` for one output, preserving the rest of the file.
    pub fn save_output_scale(output_name: &str, scale: f64) {
        let output_name = output_name.trim();
        if output_name.is_empty() || !scale.is_finite() || scale <= 0.0 {
            warn!(
                "Refusing to save invalid output scale: output={:?} scale={}",
                output_name, scale
            );
            return;
        }
        // Trim trailing zeros so 1.0 stays "1", 1.25 stays "1.25".
        let literal = format!("{}", scale);
        write_output_key(output_name, "scale", &literal, "scale");
    }

    /// Set the place of one output, in logical pixels.
    pub fn save_output_position(output_name: &str, x: i32, y: i32) {
        let output_name = output_name.trim();
        if output_name.is_empty() {
            warn!("Refusing to save output position for empty output name");
            return;
        }
        let literal = format!("{{ x = {x}, y = {y} }}");
        write_output_key(output_name, "position", &literal, "position");
    }

    /// Set the `transform` (rotation) for one output. `None` removes the key
    /// (back to normal orientation). Accepts "90"/"180"/"270"/"normal"/flips.
    pub fn save_output_transform(output_name: &str, transform: Option<&str>) {
        let output_name = output_name.trim();
        if output_name.is_empty() {
            warn!("Refusing to save output transform for empty output name");
            return;
        }
        match transform {
            Some(t) => {
                let literal = format!("{:?}", t); // quoted TOML string
                write_output_key(output_name, "transform", &literal, "transform");
            }
            None => remove_output_key(output_name, "transform"),
        }
    }

    /// Scan explicit wallpaper roots, verified packages and the current selection.
    pub fn scan_wallpaper_dirs() -> Vec<WallpaperEntry> {
        let home = std::env::var("HOME").unwrap_or_default();
        let home = std::path::PathBuf::from(home);
        let roots = [
            std::path::PathBuf::from("/usr/share/wallpapers"),
            std::path::PathBuf::from("/usr/share/backgrounds"),
            home.join(".local/share/wallpapers"),
            home.join("Pictures/Wallpapers"),
            home.join("Bilder/Hintergründe"),
        ];
        let current = Self::load().wallpaper.map(|wallpaper| {
            wallpaper
                .path
                .strip_prefix("~/")
                .map(|tail| home.join(tail).to_string_lossy().into_owned())
                .unwrap_or(wallpaper.path)
        });
        let mut entries = wallpaper_catalog::scan(&roots, current.as_deref());
        // The themes' own pictures come first; the user always has those.
        let themes = crate::ThemeManager::new();
        let mut own: Vec<WallpaperEntry> = themes
            .available_themes()
            .into_iter()
            .filter_map(|name| {
                let dir = themes.theme_dirs().iter().map(|d| d.join(&name)).find(|d| d.join("theme.toml").is_file())?;
                let assets = dir.join("assets");
                let path = ["wallpaper.png", "wallpaper.jpg"].map(|file| assets.join(file)).into_iter().find(|p| p.is_file())?;
                Some({
                    let path = path.to_string_lossy().into_owned();
                    WallpaperEntry {
                        display_name: theme_wallpaper_name(&name),
                        apply_path: path.clone(),
                        thumbnail_path: path,
                    }
                })
            })
            .collect();
        entries.retain(|entry| !own.iter().any(|o| o.apply_path == entry.apply_path));
        own.append(&mut entries);
        own
    }
}

/// Display name of a theme's own wallpaper.
/// The section `[panel]` with the pinned programs.
pub(super) fn pinned_section(apps: &[PinnedAppConfig]) -> String {
    let mut out = String::from("\n[panel]\npinned = [\n");
    for app in apps {
        let icon_part = app
            .icon
            .as_deref()
            .map_or(String::new(), |i| format!(", icon = {:?}", i));
        // Only where there are any: older versions do not know the key.
        let args_part = if app.args.is_empty() {
            String::new()
        } else {
            format!(", args = {:?}", app.args)
        };
        out.push_str(&format!(
            "  {{ label = {:?}, program = {:?}{args_part}{icon_part} }},\n",
            app.label, app.program
        ));
    }
    out.push_str("]\n");
    out
}

fn theme_wallpaper_name(theme: &str) -> String {
    let Some(look) = niwoe_tokens::Look::named(theme) else {
        return format!("NIWOE {theme}");
    };
    let side = if look.light { "hell" } else { "dunkel" };
    format!("{} {side}", crate::world_name(look.world))
}

#[cfg(test)]
mod layout_tests {
    use super::names_layout;

    #[test]
    fn the_installer_file_has_no_layout_until_one_is_chosen() {
        assert!(!names_layout("[general]\ntheme = \"dark\"\n"));
        assert!(!names_layout("[input]\nkeyboard_layout = \"de\"\n"));
        assert!(names_layout("[general]\nlayout = \"floating\"\n"));
        // Broken: leave it alone.
        assert!(names_layout("[general"));
    }
}
