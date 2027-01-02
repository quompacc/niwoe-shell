impl NiwoeShell {
    /// Fill the snapshots the bar starts without, on workers. Their results
    /// arrive as ordinary refresh events.
    pub(crate) fn request_startup_snapshots(&mut self) {
        self.request_settings_refresh(crate::settings_view::SettingsCategory::Sound);
        self.request_settings_refresh(crate::settings_view::SettingsCategory::Network);
        self.deck_mutation.read_power();
        self.deck_mutation.read_session();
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
        if self.default_apps.snapshot.is_none() {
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
            self.deck_mutation.read_brightness();
        }
        if category == crate::settings_view::SettingsCategory::Power {
            // Suspend and a pending restart, on a worker like the menu's.
            self.deck_mutation.read_session();
            self.deck_mutation.read_power();
        }
        if category == crate::settings_view::SettingsCategory::Restore {
            // The package service answers on its own worker.
            crate::updates::restore::open();
            self.settings.updates = crate::updates::view();
        }
        if category == crate::settings_view::SettingsCategory::Backup {
            crate::backup::open();
            self.settings.backup = crate::backup::view();
        }
        if !crate::settings_refresh::supports(category) {
            return;
        }
        if !self.settings.refresh_inflight.insert(category) {
            return;
        }
        if category == crate::settings_view::SettingsCategory::DefaultApps {
            self.default_apps.status.start(change.is_some());
            self.page.settings.nav.widget_focus = None;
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
            let category = result.category;
            self.settings.refresh_inflight.remove(&category);
            if self.apply_settings_data(qh, category, result.data)
                && self.page.settings.is_open()
                && self.effective_settings_category() == category
            {
                self.draw_settings(qh, RepaintReason::Ipc);
            }
        }
    }

    /// Take a worker's result in. False when it was stale and asked anew,
    /// so the page has nothing new to show.
    fn apply_settings_data(
        &mut self,
        qh: &QueueHandle<Self>,
        category: crate::settings_view::SettingsCategory,
        data: crate::settings_refresh::SettingsData,
    ) -> bool {
        use crate::settings_refresh::SettingsData;
        match data {
            SettingsData::SystemInfo(value) => self.settings.system_info = value,
            SettingsData::Clock(value) => self.take_clock_state(qh, value),
            SettingsData::Users(value) => self.settings.user_accounts = value,
            SettingsData::TouchStick => {
                // Its worker goes on.
                self.settings.refresh_inflight.insert(category);
                self.show_stick_step(Some(crate::yubikeys::Step::Touch));
            }
            SettingsData::Printers(value) => self.settings.printers = value,
            SettingsData::Audio(value) => self.apply_audio_snapshot(qh, value),
            SettingsData::Network(lists) => {
                self.network.profiles = lists.profiles;
                self.network.wifi_networks = lists.wifi;
                self.network.list_status = lists.status;
                self.redraw_open_side_panel(qh);
            }
            SettingsData::Bluetooth(value) => {
                self.network.bluetooth = value;
                self.side.busy = None;
                self.redraw_open_side_panel(qh);
            }
            SettingsData::DefaultApps(value) => self.apply_default_apps(value),
            SettingsData::Wallpaper(value) => return self.apply_wallpaper_catalog(category, value),
            SettingsData::Failed => {
                if category == crate::settings_view::SettingsCategory::DefaultApps {
                    self.default_apps.status.fail();
                }
                if category == crate::settings_view::SettingsCategory::Users {
                    self.show_stick_step(None);
                }
            }
            SettingsData::Cursor(value) => return self.apply_cursor_previews(category, value),
            SettingsData::Shortcuts(value) => self.apply_shortcuts(qh, value),
        }
        true
    }

    /// niri read its configuration again, so its key bindings may have
    /// changed: read them now while the Hub is open, else when it opens.
    pub(crate) fn niri_config_reloaded(&mut self) {
        let shown = self.launcher.state.open || self.page.settings.is_open();
        self.settings.shortcuts_stale = !shown;
        if shown {
            self.request_settings_refresh(crate::settings_view::SettingsCategory::Shortcuts);
        }
    }

    /// New shortcuts: the page shows them (the caller redraws it) and a
    /// Hub search that lists them follows.
    fn apply_shortcuts(&mut self, qh: &QueueHandle<Self>, value: crate::shortcuts::ShortcutList) {
        if value == self.settings.shortcuts {
            return;
        }
        let target = self.hub_selection_target();
        self.settings.shortcuts = value;
        if self.hub_visible() && self.hub_listing() {
            self.reconcile_hub_selection(target);
            self.draw_launcher(qh, RepaintReason::Ipc);
        }
    }

    /// A new sound state: the bar and the volume OSD show
    /// it; an unchanged one draws nothing.
    fn apply_audio_snapshot(&mut self, qh: &QueueHandle<Self>, value: crate::audio::AudioSnapshot) {
        self.audio.settled = value.is_settled();
        if value == self.audio.snapshot {
            return;
        }
        self.audio.snapshot = value;
        // The bar skips the repaint when its picture is unchanged.
        self.draw_panel(qh, RepaintReason::Ipc);
        if self.shared_popup.is_osd() {
            self.draw_volume_osd(qh, RepaintReason::Ipc);
        }
    }

    fn redraw_open_side_panel(&mut self, qh: &QueueHandle<Self>) {
        if self.side_panel_open() {
            self.draw_network_popup(qh, RepaintReason::Ipc);
        }
    }

    fn apply_default_apps(&mut self, value: crate::default_apps::refresh::RefreshData) {
        if default_apps_change_closes_picker(value.outcome.as_ref()) {
            // A saved choice closes its list; the sub page stays.
            self.default_apps.open = None;
        }
        self.page.settings.nav.widget_focus = None;
        self.default_apps.status.finish(value.outcome.as_ref());
        self.default_apps.snapshot = Some(value.snapshot);
    }

    /// False when the catalog was read for a wallpaper that is no longer the
    /// selected one; it is read again.
    fn apply_wallpaper_catalog(
        &mut self,
        category: crate::settings_view::SettingsCategory,
        value: crate::settings_refresh::wallpaper::WallpaperData,
    ) -> bool {
        if value.requested_selected != self.appearance.wallpaper_path {
            self.request_settings_refresh(category);
            return false;
        }
        if wallpaper_catalog_changed(&self.appearance.wallpapers, &value.catalog) {
            self.page.settings.nav.widget_focus = None;
            self.page.settings.touch = None;
        }
        self.appearance.wallpapers = value.catalog;
        self.appearance.wallpaper_thumbnails = value.previews;
        true
    }

    /// False when the previews were drawn for other cursor themes or another
    /// size; they are drawn again while the page shows them.
    fn apply_cursor_previews(
        &mut self,
        category: crate::settings_view::SettingsCategory,
        value: crate::cursor::preview::CursorPreviews,
    ) -> bool {
        if !value.matches(&self.appearance.cursor_themes, self.appearance.cursor_size) {
            if self.page.settings.is_open() && self.effective_settings_category() == category {
                self.request_settings_refresh(category);
            }
            return false;
        }
        self.appearance.cursor_previews = value;
        true
    }
}

/// A finished default-apps change that did not fail closes the picker.
fn default_apps_change_closes_picker(
    outcome: Option<&crate::default_apps::refresh::ChangeOutcome>,
) -> bool {
    outcome.is_some_and(|outcome| {
        !matches!(outcome, crate::default_apps::refresh::ChangeOutcome::Failed)
    })
}

/// The wallpapers on offer differ from the shown ones (by image, in order).
fn wallpaper_catalog_changed(
    shown: &[niwoe_config::WallpaperEntry],
    read: &[niwoe_config::WallpaperEntry],
) -> bool {
    shown
        .iter()
        .map(|e| &e.apply_path)
        .ne(read.iter().map(|e| &e.apply_path))
}
