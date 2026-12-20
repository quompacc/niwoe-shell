impl NiwoeShell {
    pub(crate) fn open_hub_on_first_login(&mut self) {
        if !self.launcher.state.open {
            self.toggle_launcher();
        }
    }

    /// Open the Hub (if closed) for one of its wide pages. The Hub's layer
    /// stays as it is: a page change is a repaint, never a new configure.
    pub(crate) fn show_control_center_layer(&mut self, qh: &QueueHandle<Self>) {
        self.launcher.window_picker = None;
        if !self.launcher.state.open {
            self.toggle_launcher();
        }
        self.settings.control_center_nav = Default::default();
        self.settings.preview_widget_state = None;
        self.launcher.dirty = true;
        self.draw_panel(qh, RepaintReason::Pointer);
    }

    pub(crate) fn return_to_hub(&mut self, qh: &QueueHandle<Self>) {
        self.settings.control_center_nav = Default::default();
        self.settings.preview_widget_state = None;
        self.launcher.settings_open = false;
        self.settings.return_to_panel = false;
        self.settings.panel_settings.open = false;
        self.bar.last_signature = None;
        self.launcher.hub_hovered = None;
        self.launcher.dirty = true;
        self.draw_panel(qh, RepaintReason::Pointer);
        self.draw_launcher(qh, RepaintReason::Pointer);
    }

    pub(crate) fn open_system_settings_from_ipc(&mut self) {
        if !self.launcher.state.open {
            self.toggle_launcher();
        }
        self.prepare_settings_category(crate::settings_view::SettingsCategory::SystemOverview);
        self.request_settings_refresh(crate::settings_view::SettingsCategory::SystemOverview);
        self.launcher.dirty = true;
    }

    pub(crate) fn toggle_launcher(&mut self) {
        self.launcher.window_picker = None;
        self.settings.return_to_panel = false;
        let open_before = self.launcher.state.open;
        if !open_before && self.calendar.open {
            self.close_calendar_popup(CommitReason::Input);
        }
        if !open_before && self.workspace_popup.open {
            self.close_workspace_popup(CommitReason::Input);
        }
        if !open_before && self.shared_popup.is_network() {
            self.close_network_popup(CommitReason::Input);
        }
        if !open_before && self.shared_popup.is_audio() {
            self.close_audio_popup(CommitReason::Input);
        }
        self.hub = Default::default();
        self.launcher.state.toggle();
        let open_after = self.launcher.state.open;
        if self.launcher.state.open {
            // Warm the grid app-icons on first open (deferred from startup).
            self.warm_launcher_icons();
            // Refresh the app list off-thread so newly-installed apps show up
            // without ever blocking the open (LAUNCH-2). The cached list renders
            // now; the fresh one swaps in within a tick.
            self.request_launcher_apps_refresh();
            // Fullscreen layer surface, transparent except for the launcher card.
            // This gives the software shadow space to render around the card
            // without moving the visible launcher away from the panel.
            self.surfaces
                .launcher
                .layer
                .set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
            self.surfaces.launcher.layer.set_margin(0, 0, 0, 0);
            self.surfaces.launcher.layer.set_exclusive_zone(-1);
            self.surfaces.launcher.layer.set_size(0, 0);
            self.surfaces
                .launcher
                .layer
                .set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
            tracing::debug!(
                "launcher focus request: keyboard_interactivity=Exclusive (fullscreen)"
            );
            self.launcher.is_fullscreen = true;
            self.surfaces.launcher.configured = false;
            self.commit_surface(CommitSurfaceKind::Launcher, CommitReason::Input);
            self.launcher.search_query.clear();
            self.launcher.hub_search_active = false;
            self.launcher.hub_hovered = None;
        } else {
            self.launcher.is_fullscreen = false;
            self.launcher.settings_open = false;
            self.settings.panel_settings.open = false;
            self.bar.last_signature = None;
            self.launcher.hub_search_active = false;
            self.settings.category = crate::settings_view::SettingsCategory::default();
            self.surfaces
                .launcher
                .layer
                .set_keyboard_interactivity(KeyboardInteractivity::OnDemand);
            tracing::debug!("launcher focus release: keyboard_interactivity=OnDemand");
        }
        // Force a panel re-commit on launcher toggle to avoid stale/missing panel attachment.
        self.bar.last_signature = None;
        self.launcher.dirty = true;
        tracing::debug!(
            "toggle_launcher: open_before={} open_after={} panel_configured={} launcher_configured={} launcher_size={}x{} launcher_dirty={} keyboard_focus={:?}",
            open_before,
            open_after,
            self.surfaces.panel.configured,
            self.surfaces.launcher.configured,
            self.surfaces.launcher.width,
            self.surfaces.launcher.height,
            self.launcher.dirty,
            self.seat.keyboard_focus
        );
    }

    pub(crate) fn open_settings_category(
        &mut self,
        qh: &QueueHandle<Self>,
        category: crate::settings_view::SettingsCategory,
    ) {
        if self.calendar.open {
            self.close_calendar_popup(CommitReason::Input);
        }
        if self.workspace_popup.open {
            self.close_workspace_popup(CommitReason::Input);
        }
        if self.shared_popup.is_network() {
            self.close_network_popup(CommitReason::Input);
        }
        if self.shared_popup.is_audio() {
            self.close_audio_popup(CommitReason::Input);
        }
        if !self.launcher.state.open {
            self.toggle_launcher();
        }
        self.prepare_settings_category(category);
        self.settings.display_mode_dropdown_open = None;
        self.settings.display_pages = Default::default();
        self.request_settings_refresh(category);
        self.launcher.dirty = true;
        self.draw_panel(qh, RepaintReason::Pointer);
        self.draw_launcher(qh, RepaintReason::Pointer);
    }

    fn prepare_settings_category(&mut self, category: crate::settings_view::SettingsCategory) {
        if !self.launcher.settings_open {
            self.settings.return_to_panel = self.settings.panel_settings.open;
        }
        // Keep a panel draft while visiting its settings; Escape restores
        // this exact origin rather than silently discarding it.
        self.settings.control_center_nav = Default::default();
        self.settings.preview_widget_state = None;
        self.settings.search.clear();
        self.default_apps.picker_open = None;
        self.default_apps.page = 0;
        self.settings.display_mode_dropdown_open = None;
        self.settings.display_pages = Default::default();
        self.launcher.settings_open = true;
        self.settings.category = category;
        self.appearance.wallpaper_page = 0;
        self.settings.provider_page = 0;
        if category == crate::settings_view::SettingsCategory::Network {
            self.wifi_modal.prompt = None;
            self.wifi_modal.input.clear();
        }
    }

    pub(crate) fn close_settings(&mut self, qh: &QueueHandle<Self>, reason: RepaintReason) {
        self.launcher.settings_open = false;
        self.settings.preview_widget_state = None;
        if self.settings.return_to_panel && self.settings.panel_settings.open {
            self.launcher.dirty = true;
            self.draw_launcher(qh, reason);
        } else {
            self.return_to_hub(qh);
        }
        self.settings.return_to_panel = false;
    }

    fn open_sound_settings_from_tray(&mut self, reason: CommitReason) {
        if self.calendar.open {
            self.close_calendar_popup(reason);
        }
        if self.workspace_popup.open {
            self.close_workspace_popup(reason);
        }
        if self.shared_popup.is_network() {
            self.close_network_popup(reason);
        }
        if self.shared_popup.is_audio() {
            self.close_audio_popup(reason);
        }
        if !self.launcher.state.open {
            self.toggle_launcher();
        }
        self.prepare_settings_category(crate::settings_view::SettingsCategory::Sound);
        self.request_settings_refresh(crate::settings_view::SettingsCategory::Sound);
        self.launcher.dirty = true;
    }

    fn open_network_settings_from_tray(&mut self, reason: CommitReason) {
        if self.calendar.open {
            self.close_calendar_popup(reason);
        }
        if self.workspace_popup.open {
            self.close_workspace_popup(reason);
        }
        if self.shared_popup.is_network() {
            self.close_network_popup(reason);
        }
        if self.shared_popup.is_audio() {
            self.close_audio_popup(reason);
        }
        if !self.launcher.state.open {
            self.toggle_launcher();
        }
        self.prepare_settings_category(crate::settings_view::SettingsCategory::Network);
        self.request_settings_refresh(crate::settings_view::SettingsCategory::Network);
        self.launcher.dirty = true;
    }

    pub(super) fn toggle_calendar_popup(&mut self, reason: CommitReason) {
        if self.calendar.open {
            self.close_calendar_popup(reason);
            return;
        }

        if self.shared_popup.is_network() {
            self.close_network_popup(reason);
        }
        if self.workspace_popup.open {
            self.close_workspace_popup(reason);
        }

        if self.launcher.state.open {
            self.launcher.state.close();
            self.surfaces
                .launcher
                .layer
                .set_keyboard_interactivity(KeyboardInteractivity::OnDemand);
            self.unmap_launcher(reason);
        }

        self.calendar.open = true;
        self.surfaces.calendar.layer.set_anchor(Anchor::TOP);
        self.surfaces
            .calendar
            .layer
            .set_margin(crate::PANEL_POPUP_TOP_MARGIN, 0, 0, 0);
        self.surfaces.calendar.layer.set_exclusive_zone(0);
        self.surfaces.calendar.layer.set_size(
            crate::popup_surface_w(crate::CALENDAR_POPUP_WIDTH),
            crate::popup_surface_h(crate::CALENDAR_POPUP_HEIGHT),
        );
        self.surfaces
            .calendar
            .layer
            // On demand, not exclusive: a click on a window still moves the
            // focus there, and niri's focus event closes the popup.
            .set_keyboard_interactivity(KeyboardInteractivity::OnDemand);
        self.surfaces.calendar.width = crate::popup_surface_w(crate::CALENDAR_POPUP_WIDTH);
        self.surfaces.calendar.height = crate::popup_surface_h(crate::CALENDAR_POPUP_HEIGHT);
        self.calendar.dirty = true;
        // Ask niri for a configure; the popup is drawn when it arrives.
        if !self.surfaces.calendar.configured {
            self.surfaces.calendar.layer.commit();
        }
        tracing::debug!(
            "toggle_calendar_popup: open_after={} configured={} size={}x{} keyboard_focus={:?}",
            self.calendar.open,
            self.surfaces.calendar.configured,
            self.surfaces.calendar.width,
            self.surfaces.calendar.height,
            self.seat.keyboard_focus
        );
    }

    pub(crate) fn close_calendar_popup(&mut self, reason: CommitReason) -> bool {
        if !self.calendar.open {
            return false;
        }
        self.calendar.open = false;
        self.surfaces
            .calendar
            .layer
            .set_keyboard_interactivity(KeyboardInteractivity::OnDemand);
        self.unmap_calendar_popup(reason);
        tracing::debug!(
            "close_calendar_popup: open_after={} configured={} keyboard_focus={:?}",
            self.calendar.open,
            self.surfaces.calendar.configured,
            self.seat.keyboard_focus
        );
        true
    }

    pub(super) fn toggle_workspace_popup(&mut self, reason: CommitReason) {
        if self.workspace_popup.open {
            self.close_workspace_popup(reason);
            return;
        }

        if self.launcher.state.open {
            self.launcher.state.close();
            self.surfaces
                .launcher
                .layer
                .set_keyboard_interactivity(KeyboardInteractivity::OnDemand);
            self.unmap_launcher(reason);
        }

        if self.calendar.open {
            self.close_calendar_popup(reason);
        }
        if self.shared_popup.is_network() {
            self.close_network_popup(reason);
        }

        self.workspace_popup
            .state
            .select_active(self.panel_active_workspace());
        self.close_desktop_context_menu_from_ipc();
        self.workspace_popup.open = true;
        self.workspace_popup.hover_idx = None;
        self.surfaces
            .workspace
            .layer
            .set_anchor(Anchor::TOP | Anchor::LEFT);
        self.surfaces.workspace.layer.set_margin(
            crate::PANEL_POPUP_TOP_MARGIN,
            0,
            0,
            self.workspace_popup_left_margin(),
        );
        self.surfaces.workspace.layer.set_exclusive_zone(0);
        self.surfaces.workspace.layer.set_size(
            crate::popup_surface_w(crate::WORKSPACE_POPUP_WIDTH),
            crate::popup_surface_h(crate::WORKSPACE_POPUP_HEIGHT),
        );
        self.surfaces
            .workspace
            .layer
            // On demand, not exclusive: a click on a window still moves the
            // focus there, and niri's focus event closes the popup.
            .set_keyboard_interactivity(KeyboardInteractivity::OnDemand);
        self.surfaces.workspace.width = crate::popup_surface_w(crate::WORKSPACE_POPUP_WIDTH);
        self.surfaces.workspace.height = crate::popup_surface_h(crate::WORKSPACE_POPUP_HEIGHT);
        self.workspace_popup.dirty = true;
        // Ask niri for a configure; the popup is drawn when it arrives.
        if !self.surfaces.workspace.configured {
            self.surfaces.workspace.layer.commit();
        }
        tracing::debug!(
            "toggle_workspace_popup: open_after={} configured={} size={}x{} keyboard_focus={:?}",
            self.workspace_popup.open,
            self.surfaces.workspace.configured,
            self.surfaces.workspace.width,
            self.surfaces.workspace.height,
            self.seat.keyboard_focus
        );
    }

    pub(crate) fn close_workspace_popup(&mut self, reason: CommitReason) -> bool {
        if !self.workspace_popup.open {
            return false;
        }
        self.workspace_popup.open = false;
        self.workspace_popup.hover_idx = None;
        self.surfaces
            .workspace
            .layer
            .set_keyboard_interactivity(KeyboardInteractivity::OnDemand);
        self.unmap_workspace_popup(reason);
        tracing::debug!(
            "close_workspace_popup: open_after={} configured={} keyboard_focus={:?}",
            self.workspace_popup.open,
            self.surfaces.workspace.configured,
            self.seat.keyboard_focus
        );
        true
    }

    pub(crate) fn toggle_network_popup(&mut self, reason: CommitReason) {
        if self.shared_popup.is_network() {
            self.close_network_popup(reason);
            return;
        }
        self.close_shared_popup(reason);

        if self.launcher.state.open {
            self.launcher.state.close();
            self.surfaces
                .launcher
                .layer
                .set_keyboard_interactivity(KeyboardInteractivity::OnDemand);
            self.unmap_launcher(reason);
        }
        if self.calendar.open {
            self.close_calendar_popup(reason);
        }
        if self.workspace_popup.open {
            self.close_workspace_popup(reason);
        }

        self.shared_popup = SharedPopup::Network;
        self.reschedule_tick();
        self.network.popup_tab = crate::network_popup::NetworkTab::Status;
        crate::quick_settings_popup::reset_keyboard_focus();
        // Read the live state on open, off the event loop: the menu shows
        // the last state at once and repaints if the read differs. The
        // Wi-Fi list is read too; nmcli rescans when its results are old.
        // While open, nmcli monitor's events refresh both.
        self.request_network_read();
        self.request_settings_refresh(crate::settings_view::SettingsCategory::Network);
        self.request_settings_refresh(crate::settings_view::SettingsCategory::Bluetooth);
        self.deck_mutation.read_session();
        self.surfaces
            .network
            .layer
            .set_anchor(Anchor::TOP | Anchor::RIGHT);
        self.surfaces.network.layer.set_margin(
            crate::PANEL_POPUP_TOP_MARGIN,
            crate::NETWORK_POPUP_RIGHT_MARGIN,
            0,
            0,
        );
        self.surfaces.network.layer.set_exclusive_zone(0);
        self.surfaces.network.layer.set_size(
            crate::popup_surface_w(crate::NETWORK_POPUP_WIDTH),
            crate::popup_surface_h(crate::NETWORK_POPUP_HEIGHT),
        );
        self.surfaces
            .network
            .layer
            .set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
        self.surfaces.network.width = crate::popup_surface_w(crate::NETWORK_POPUP_WIDTH);
        self.surfaces.network.height = crate::popup_surface_h(crate::NETWORK_POPUP_HEIGHT);
        self.network.dirty = true;
        // If we just unmapped (transitioning from another shared-layer popup),
        // flush the pending state so the compositor sends a fresh configure
        // before any buffer commit. draw_network_popup will skip until the
        // configure handler flips network_configured back to true.
        if !self.surfaces.network.configured {
            self.surfaces.network.layer.commit();
        }
        tracing::debug!(
            "toggle_network_popup: open_after={} configured={} size={}x{} keyboard_focus={:?}",
            self.shared_popup.is_network(),
            self.surfaces.network.configured,
            self.surfaces.network.width,
            self.surfaces.network.height,
            self.seat.keyboard_focus
        );
    }
}
