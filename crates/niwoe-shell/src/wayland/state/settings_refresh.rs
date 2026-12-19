impl NiwoeShell {
    /// Fill the snapshots the bar starts without, on workers. Their results
    /// arrive as ordinary refresh events.
    pub(crate) fn request_startup_snapshots(&mut self) {
        self.request_settings_refresh(crate::settings_view::SettingsCategory::Sound);
        self.request_settings_refresh(crate::settings_view::SettingsCategory::Network);
        self.deck_mutation.read_power();
    }

    pub(crate) fn request_settings_refresh(
        &mut self,
        category: crate::settings_view::SettingsCategory,
    ) {
        self.request_settings_refresh_with_default_apps(category, None);
    }

    pub(crate) fn start_default_apps_change(
        &mut self,
        request: crate::default_apps::refresh::ChangeRequest,
    ) {
        if self.default_apps.index.is_none() {
            return;
        }
        self.request_settings_refresh_with_default_apps(
            crate::settings_view::SettingsCategory::DefaultApps,
            Some(request),
        );
    }

    fn request_settings_refresh_with_default_apps(
        &mut self,
        category: crate::settings_view::SettingsCategory,
        change: Option<crate::default_apps::refresh::ChangeRequest>,
    ) {
        if category == crate::settings_view::SettingsCategory::Display {
            // niri answers at once; no worker needed.
            self.refresh_outputs();
        }
        if !crate::settings_refresh::supports(category) {
            return;
        }
        if !self.settings.refresh_inflight.insert(category) {
            return;
        }
        if category == crate::settings_view::SettingsCategory::DefaultApps {
            self.default_apps.status.start(change.is_some());
            self.settings.control_center_nav.widget_focus = None;
        }
        crate::settings_refresh::spawn(
            category,
            crate::settings_refresh::wallpaper::WallpaperRequest {
                selected: self.appearance.wallpaper_path.clone(),
                previous: self.appearance.wallpaper_thumbnails.clone(),
            },
            crate::cursor::preview::CursorRequest {
                themes: self.appearance.cursor_themes.clone(),
                size: self.appearance.cursor_size,
                previous: self.appearance.cursor_previews.clone(),
            },
            self.icon_cache.loader_config(),
            change,
            self.settings.refresh_tx.clone(),
        );
    }

    pub(crate) fn poll_settings_refresh(&mut self, qh: &QueueHandle<Self>) {
        while let Ok(result) = self.settings.refresh_rx.try_recv() {
            self.settings.refresh_inflight.remove(&result.category);
            match result.data {
                crate::settings_refresh::SettingsData::SystemInfo(value) => {
                    self.settings.system_info = value;
                }
                crate::settings_refresh::SettingsData::Users(value) => {
                    self.settings.user_accounts = value;
                }
                crate::settings_refresh::SettingsData::Printers(value) => {
                    self.settings.printers = value;
                }
                crate::settings_refresh::SettingsData::Audio(value) => {
                    self.audio.settled = value.is_settled();
                    if value != self.audio.snapshot {
                        self.audio.snapshot = value;
                        // The bar skips the repaint when its picture is unchanged.
                        self.draw_panel(qh, RepaintReason::Ipc);
                        self.draw_audio_popup(qh, RepaintReason::Ipc);
                        if self.shared_popup.is_osd() {
                            self.draw_volume_osd(qh, RepaintReason::Ipc);
                        }
                    }
                }
                crate::settings_refresh::SettingsData::Network(lists) => {
                    self.network.profiles = lists.profiles;
                    self.network.wifi_networks = lists.wifi;
                    self.network.list_status = lists.status;
                    if self.shared_popup.is_network()
                        && self.network.popup_tab == crate::network_popup::NetworkTab::Wifi
                    {
                        self.draw_network_popup(qh, RepaintReason::Ipc);
                    }
                }
                crate::settings_refresh::SettingsData::Bluetooth(value) => {
                    self.network.bluetooth = value;
                    if self.shared_popup.is_network()
                        && self.network.popup_tab == crate::network_popup::NetworkTab::Status
                    {
                        self.draw_network_popup(qh, RepaintReason::Ipc);
                    }
                }
                crate::settings_refresh::SettingsData::DefaultApps(value) => {
                    if value.outcome.as_ref().is_some_and(|outcome| {
                        !matches!(outcome, crate::default_apps::refresh::ChangeOutcome::Failed)
                    }) {
                        self.default_apps.picker_open = None;
                        self.default_apps.page = 0;
                    }
                    self.settings.control_center_nav.widget_focus = None;
                    self.default_apps
                        .status
                        .finish(value.failed_reads, value.outcome.as_ref());
                    self.default_apps.index = Some(value.index);
                    self.default_apps.current = value.current;
                }
                crate::settings_refresh::SettingsData::Wallpaper(value) => {
                    if value.requested_selected != self.appearance.wallpaper_path {
                        self.request_settings_refresh(result.category);
                        continue;
                    }
                    let changed = self
                        .appearance
                        .wallpapers
                        .iter()
                        .map(|e| &e.apply_path)
                        .ne(value.catalog.iter().map(|e| &e.apply_path));
                    if changed {
                        self.appearance.wallpaper_page = 0;
                        self.settings.control_center_nav.widget_focus = None;
                        self.settings.preview_widget_state = None;
                    }
                    self.appearance.wallpapers = value.catalog;
                    self.appearance.wallpaper_thumbnails = value.previews;
                }
                crate::settings_refresh::SettingsData::Failed => {
                    if result.category == crate::settings_view::SettingsCategory::DefaultApps {
                        self.default_apps.status.fail();
                    }
                }
                crate::settings_refresh::SettingsData::Cursor(value) => {
                    if !value.matches(&self.appearance.cursor_themes, self.appearance.cursor_size) {
                        if self.launcher.settings_open
                            && self.effective_settings_category() == result.category
                        {
                            self.request_settings_refresh(result.category);
                        }
                        continue;
                    }
                    self.appearance.cursor_previews = value;
                }
            }
            if self.launcher.state.open
                && self.launcher.settings_open
                && self.effective_settings_category() == result.category
            {
                self.draw_launcher(qh, RepaintReason::Ipc);
            }
        }
    }
}
