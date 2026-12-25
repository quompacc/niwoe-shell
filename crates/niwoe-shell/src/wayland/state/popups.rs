impl NiwoeShell {
    /// After every dispatch: open the Hub of the first login.
    pub(crate) fn open_due_hub(&mut self) {
        if self.launcher.due && !self.screens.is_empty() {
            self.launcher.due = false;
            if !self.launcher.state.open {
                self.toggle_launcher();
                self.ask_for_layout();
            }
        }
    }

    /// The bar went to another monitor: an open Hub goes along.
    pub(crate) fn keep_hub_beside_bar(&mut self) {
        let here = self.screen_on(self.surfaces.launcher.output.as_ref());
        let beside = here.is_some_and(|screen| screen.with_bar);
        if self.launcher.state.open && !beside && self.popup_screen().is_some() {
            self.map_launcher();
            self.launcher.dirty = true;
        }
    }

    /// Fullscreen layer surface, transparent except for the launcher card.
    /// This gives the software shadow space to render around the card
    /// without moving the visible launcher away from the panel.
    fn map_launcher(&mut self) {
        self.place_popup(Popup::Launcher);
        let layer = &self.surfaces.launcher.layer;
        layer.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
        layer.set_margin(0, 0, 0, 0);
        layer.set_exclusive_zone(-1);
        layer.set_size(0, 0);
        layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
        self.launcher.is_fullscreen = true;
        self.commit_launcher(CommitReason::Input);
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
        self.launcher.welcome = None;
        self.store.open = false;
        self.invalidate_bars();
        self.launcher.hub_hovered = None;
        self.launcher.dirty = true;
        self.draw_panel(qh, RepaintReason::Pointer);
        self.draw_launcher(qh, RepaintReason::Pointer);
    }

    pub(crate) fn open_system_settings_from_ipc(&mut self) {
        if !self.launcher.state.open {
            self.toggle_launcher();
        }
        self.focus_bar_monitor();
        self.prepare_settings_category(crate::settings_view::SettingsCategory::SystemOverview);
        self.request_settings_refresh(crate::settings_view::SettingsCategory::SystemOverview);
        self.launcher.dirty = true;
    }

    pub(crate) fn toggle_launcher(&mut self) {
        self.launcher.window_picker = None;
        self.launcher.welcome = None;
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
            self.open_start_menu();
            // The taskbar's start menu has the session: is a restart due?
            if crate::bar_place::compact() {
                self.deck_mutation.read_session();
            }
            self.map_launcher();
            self.launcher.search_query.clear();
            self.launcher.hub_search_active = false;
            self.launcher.hub_hovered = None;
        } else {
            self.launcher.is_fullscreen = false;
            self.launcher.settings_open = false;
            self.store.open = false;
            self.invalidate_bars();
            self.launcher.hub_search_active = false;
            self.settings.category = crate::settings_view::SettingsCategory::default();
            self.surfaces
                .launcher
                .layer
                .set_keyboard_interactivity(KeyboardInteractivity::OnDemand);
            tracing::debug!("launcher focus release: keyboard_interactivity=OnDemand");
        }
        // Force a panel re-commit on launcher toggle to avoid stale/missing panel attachment.
        self.invalidate_bars();
        self.launcher.dirty = true;
        tracing::debug!(
            "toggle_launcher: open_before={} open_after={} launcher_configured={} launcher_size={}x{} launcher_dirty={} keyboard_focus={:?}",
            open_before,
            open_after,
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
        self.settings.display_pages = Default::default();
        self.request_settings_refresh(category);
        self.launcher.dirty = true;
        self.draw_panel(qh, RepaintReason::Pointer);
        self.draw_launcher(qh, RepaintReason::Pointer);
    }

    fn prepare_settings_category(&mut self, category: crate::settings_view::SettingsCategory) {
        // A Leiste draft stays open behind while another page is visited,
        // so the sidebar can lead back to it; Esc leads to the Hub.
        self.settings.control_center_nav = Default::default();
        self.settings.preview_widget_state = None;
        self.settings.search.clear();
        self.default_apps.reset_view();
        self.settings.display_pages = Default::default();
        self.launcher.settings_open = true;
        self.store.open = false;
        self.settings.category = category;
        self.settings.form = Default::default();
        self.settings.user_edit = None;
        self.settings.clock_edit = None;
        if category == crate::settings_view::SettingsCategory::Network {
            self.wifi_modal.prompt = None;
            self.wifi_modal.input.clear();
        }
    }

    pub(crate) fn close_settings(&mut self, qh: &QueueHandle<Self>) {
        self.launcher.settings_open = false;
        self.settings.preview_widget_state = None;
        // The pages are peers: Esc leads to the Hub, also after a visit
        // to the Leiste page, whose draft may still be open behind.
        self.return_to_hub(qh);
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

        self.place_popup(Popup::Calendar);
        self.calendar.open = true;
        crate::bar_place::popup(&self.surfaces.calendar.layer, crate::bar_place::at_clock());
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
        self.place_popup(Popup::Workspace);
        self.workspace_popup.open = true;
        self.workspace_popup.hover_idx = None;
        crate::bar_place::popup(&self.surfaces.workspace.layer, crate::bar_place::Along::Left(self.workspace_popup_left_margin()));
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

        // The side panel opens beside the Hub: its screenshot button is also
        // for pictures of the settings and the store.
        if self.launcher.state.open && self.bar.session_menu {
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

        self.place_popup(Popup::Shared);
        self.shared_popup = SharedPopup::Network;
        self.reschedule_tick();
        crate::session_menu::reset_focus();
        // Read the live state on open, off the event loop: the menu shows
        // the last state at once and repaints if the read differs. The
        // Wi-Fi list is read too; nmcli rescans when its results are old.
        // While open, nmcli monitor's events refresh both.
        self.request_network_read();
        self.request_settings_refresh(crate::settings_view::SettingsCategory::Network);
        self.request_settings_refresh(crate::settings_view::SettingsCategory::Bluetooth);
        self.deck_mutation.read_session();
        if !self.bar.session_menu {
            self.place_side_panel();
            self.network.dirty = true;
            // Drawn with the configure that answers this.
            self.surfaces.network.configured = false;
            self.surfaces.network.layer.commit();
            return;
        }
        crate::bar_place::popup(&self.surfaces.network.layer, crate::bar_place::Along::Right(crate::NETWORK_POPUP_RIGHT_MARGIN));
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
