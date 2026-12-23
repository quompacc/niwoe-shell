impl NiwoeShell {
    pub(crate) fn close_status_notifier_menu(&mut self, reason: CommitReason) -> bool {
        if !self.shared_popup.is_status_notifier_menu() {
            return false;
        }
        self.shared_popup = SharedPopup::None;
        self.surfaces.network.layer
            .set_keyboard_interactivity(KeyboardInteractivity::OnDemand);
        self.unmap_status_notifier_menu(reason);
        true
    }

    /// Close the tray menu when its item left the tray: its entries would
    /// act on an application that is gone.
    pub(crate) fn close_orphaned_status_notifier_menu(&mut self) {
        let orphaned = self.shared_popup.status_notifier_menu().is_some_and(|menu| {
            match &menu.of {
                super::shared_popup::MenuOf::Tray { service, .. } => {
                    !self.tray.items.iter().any(|item| item.service == *service)
                }
                super::shared_popup::MenuOf::Task(_) => false,
            }
        });
        if orphaned {
            self.close_status_notifier_menu(CommitReason::UnknownOther);
        }
    }

    /// Returns true (and clears the armed state) if `id` matches the
    /// currently-armed power button and it is still within the timeout
    /// window. Caller should then execute the destructive action.
    pub(crate) fn try_consume_armed_power(&mut self, id: &str) -> bool {
        let armed_now = self
            .power.armed
            .as_ref()
            .map(|(armed_id, t)| {
                armed_id == id && t.elapsed().as_millis() < crate::POWER_ARM_TIMEOUT_MS
            })
            .unwrap_or(false);
        if armed_now {
            self.power.armed = None;
        }
        armed_now
    }

    /// Arm a power button (1st click of a confirm-twice action). Replaces any
    /// previously-armed button and repaints the launcher when visible.
    pub(crate) fn arm_power(&mut self, qh: &QueueHandle<Self>, id: &str) {
        self.power.armed = Some((id.to_string(), std::time::Instant::now()));
        self.reschedule_tick();
        if self.launcher.state.open {
            self.draw_launcher(qh, crate::wayland::RepaintReason::Pointer);
        }
    }

    pub(crate) fn close_launcher_after_launch(
        &mut self,
        qh: &QueueHandle<Self>,
        reason: RepaintReason,
    ) {
        if !self.launcher.state.open {
            return;
        }
        self.launcher.state.close();
        self.launcher.window_picker = None;
        self.launcher.settings_open = false;
        self.settings.panel_settings.open = false;
        self.store.open = false;
        self.invalidate_bars();
        self.settings.pinned_adding = false;
        self.close_workspace_details();
        self.launcher.search_query.clear();
        self.launcher.hub_hovered = None;
        self.surfaces.launcher.layer
            .set_keyboard_interactivity(KeyboardInteractivity::OnDemand);
        self.unmap_launcher(CommitReason::Input);
        self.draw_panel(qh, reason);
    }

    pub(crate) fn apply_wallpaper(
        &mut self,
        qh: &QueueHandle<Self>,
        path: String,
        mode: niwoe_config::WallpaperMode,
    ) {
        niwoe_config::NiwoeConfig::save_wallpaper(&path, mode);
        self.appearance.wallpaper_path = Some(path);
        self.request_settings_refresh(crate::settings_view::SettingsCategory::Wallpaper);
        self.appearance.wallpaper_mode = mode;
        self.request_wallpaper();
        tracing::info!(
            "Wallpaper applied: path={:?} mode={:?}",
            self.appearance.wallpaper_path,
            mode
        );
        if self.launcher.settings_open {
            self.draw_launcher(qh, crate::wayland::RepaintReason::Pointer);
        }
    }

    pub(crate) fn save_pinned_apps(&self) {
        let configs: Vec<niwoe_config::PinnedAppConfig> = self
            .bar.pinned_apps
            .iter()
            .map(|a| niwoe_config::PinnedAppConfig {
                label: a.label.clone(),
                program: a.program.clone(),
                args: a.args.clone(),
                icon: a.icon_name.clone(),
            })
            .collect();
        niwoe_config::NiwoeConfig::save_pinned_apps(&configs);
    }

    pub(crate) fn save_hidden_apps(&self) {
        let path = hidden_apps_path();
        let content: String = self
            .launcher.hidden_execs
            .iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let _ = niwoe_config::atomic_file::write_atomic(
            std::path::Path::new(&path),
            content.as_bytes(),
            niwoe_config::atomic_file::MODE_PRIVATE,
        );
    }

    pub(crate) fn spawn_file_picker(&mut self) {
        if self.appearance.wallpaper_picker_rx.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.appearance.wallpaper_picker_rx = Some(rx);
        let wayland_display =
            std::env::var("WAYLAND_DISPLAY").unwrap_or_else(|_| "wayland-1".into());
        std::thread::spawn(move || {
            let out = std::process::Command::new(WALLPAPER_PICKER)
                .args(wallpaper_picker_args())
                .env("WAYLAND_DISPLAY", &wayland_display)
                .env("GDK_BACKEND", "wayland")
                .output();
            match out {
                Ok(o) if o.status.success() => {
                    let path = String::from_utf8_lossy(&o.stdout).trim().to_string();
                    if !path.is_empty() {
                        let _ = tx.send(path);
                    }
                    crate::wake::wake();
                }
                Ok(o) => tracing::warn!(
                    "wallpaper picker exited {:?}: {}",
                    o.status,
                    String::from_utf8_lossy(&o.stderr).trim()
                ),
                Err(e) => tracing::warn!("wallpaper picker spawn failed: {}", e),
            }
        });
    }

    pub(crate) fn poll_wallpaper_picker(&mut self) -> Option<String> {
        let rx = self.appearance.wallpaper_picker_rx.as_ref()?;
        match rx.try_recv() {
            Ok(path) => {
                self.appearance.wallpaper_picker_rx = None;
                Some(path)
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.appearance.wallpaper_picker_rx = None;
                None
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => None,
        }
    }
    /// The cursor the user chose, for other toolkits.
    pub(crate) fn cursor(&self) -> crate::theme_export::Cursor<'_> {
        crate::theme_export::Cursor {
            theme: &self.appearance.cursor_theme,
            size: self.appearance.cursor_size,
        }
    }

    /// Save the chosen cursor and hand it to niri and to GTK.
    pub(crate) fn apply_cursor(&self) {
        niwoe_config::NiwoeConfig::save_cursor(&self.appearance.cursor_theme, self.appearance.cursor_size);
        crate::session_env::set_cursor(&self.appearance.cursor_theme, self.appearance.cursor_size);
        crate::niri_settings::write(
            "cursor",
            crate::niri_settings::cursor_kdl(&self.appearance.cursor_theme, self.appearance.cursor_size),
        );
        crate::theme_export::export_theme(&self.theme, self.cursor());
    }

    /// Speak `language` (`None`: the system's) from now on. Texts made
    /// earlier are made again: shortcuts, the store's programs, the
    /// programs per type, the clock, and every surface.
    pub(crate) fn apply_language(
        &mut self,
        qh: &QueueHandle<Self>,
        language: Option<niwoe_i18n::Language>,
    ) {
        use crate::settings_view::SettingsCategory;
        if self.settings.language != language {
            self.settings.language = language;
            let code = language.map(niwoe_i18n::Language::code);
            niwoe_config::NiwoeConfig::save_language(code);
            let defaults = crate::DEFAULT_PINNED.map(|(label, _, _)| label);
            let before = defaults.map(niwoe_i18n::tr);
            niwoe_i18n::init(code);
            // The default programs in the Hub; own names stay.
            for app in &mut self.bar.pinned_apps {
                if let Some(at) = before.iter().position(|label| *label == app.label) {
                    app.label = niwoe_i18n::tr(defaults[at]).to_string();
                }
            }
            self.bar.last_clock = crate::wayland::time::formatted_time();
            self.launcher.hub_hardware = None;
            self.store.stale = true;
            self.store.rebuild(&self.launcher.state.apps);
            for category in [
                SettingsCategory::Shortcuts,
                SettingsCategory::DefaultApps,
                SettingsCategory::SystemOverview,
            ] {
                self.request_settings_refresh(category);
            }
            self.calendar.dirty = true;
            self.workspace_popup.dirty = true;
            self.network.dirty = true;
            self.audio.dirty = true;
            self.draw_panel(qh, crate::wayland::RepaintReason::Pointer);
        }
        self.draw_launcher(qh, crate::wayland::RepaintReason::Pointer);
    }

    pub(crate) fn apply_theme(&mut self, qh: &QueueHandle<Self>, name: String) {
        let mut theme_manager = niwoe_config::ThemeManager::new().for_access(self.appearance.access);
        // The old mode's own picture follows the mode; a picture the user
        // chose stays.
        let old_picture = theme_manager
            .set_theme(&self.appearance.theme_name)
            .ok()
            .and_then(|()| theme_manager.current().asset_path("wallpaper.png"));
        if let Err(e) = theme_manager.set_theme(&name) {
            tracing::warn!("apply_theme: failed to load {:?}: {}", name, e);
            return;
        }
        self.theme = theme_manager.current().config.clone();
        self.appearance.theme_name = name.clone();
        self.set_glass_covers();
        let new_picture = theme_manager.current().asset_path("wallpaper.png");
        let showing_old_picture = old_picture.as_deref().is_some_and(|old| {
            self.appearance.wallpaper_path
                .as_deref()
                .is_some_and(|path| std::path::Path::new(path) == old)
        });
        match new_picture {
            Some(picture) if showing_old_picture => {
                self.apply_wallpaper(qh, picture.to_string_lossy().into_owned(), self.appearance.wallpaper_mode);
            }
            _ => self.request_wallpaper(),
        }
        self.appearance.themes = theme_manager.available_themes();
        self.icon_cache = super::init::assets::build_icon_cache(&self.theme, &self.bar.pinned_apps);
        crate::panel_view::warm_status_notifier_icons(
            &mut self.icon_cache,
            &self.tray.items,
        );
        self.warm_workspace_icons();
        self.warm_task_icons();
        self.launcher.icons_warmed = false;
        niwoe_config::NiwoeConfig::save_theme(&name);
        crate::theme_export::export_theme(&self.theme, self.cursor());
        self.export_terminal();
        crate::niri_settings::sync_appearance(&self.theme);
        tracing::info!("Theme applied: {}", name);
        self.launcher.dirty = true;
        self.calendar.dirty = true;
        self.workspace_popup.dirty = true;
        self.network.dirty = true;
        self.audio.dirty = true;
        self.draw_panel(qh, crate::wayland::RepaintReason::Pointer);
        if self.launcher.state.open {
            self.draw_launcher(qh, crate::wayland::RepaintReason::Pointer);
        }
    }
}
