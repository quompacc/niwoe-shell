impl NiwoeShell {
    /// Close whatever the shared popup layer shows, unmapping it so the
    /// next popup starts from a fresh configure.
    pub(crate) fn close_shared_popup(&mut self, reason: CommitReason) -> bool {
        match self.shared_popup {
            SharedPopup::None => false,
            SharedPopup::Network => self.close_network_popup(reason),
            SharedPopup::Hint(_) => {
                self.close_hint();
                true
            }
            SharedPopup::Audio => self.close_audio_popup(reason),
            SharedPopup::StatusNotifierMenu(_) => self.close_status_notifier_menu(reason),
            SharedPopup::VolumeOsd
            | SharedPopup::MicrophoneOsd
            | SharedPopup::PowerProfileOsd(_) => {
                self.close_volume_osd(reason);
                true
            }
        }
    }

    pub(crate) fn close_network_popup(&mut self, reason: CommitReason) -> bool {
        if !self.shared_popup.is_network() {
            return false;
        }
        self.shared_popup = SharedPopup::None;
        self.audio.quick_settings_volume_pending = None;
        self.surfaces
            .network
            .layer
            .set_keyboard_interactivity(KeyboardInteractivity::OnDemand);
        self.unmap_network_popup(reason);
        tracing::debug!(
            "close_network_popup: open_after={} configured={} keyboard_focus={:?}",
            self.shared_popup.is_network(),
            self.surfaces.network.configured,
            self.seat.keyboard_focus
        );
        true
    }

    /// Update only the in-memory value while dragging. Rendering is immediate;
    /// the comparatively expensive platform mixer command runs once on release.
    pub(crate) fn preview_quick_settings_volume(&mut self, qh: &QueueHandle<Self>, percent: u8) {
        let percent = percent.min(100);
        self.audio.quick_settings_volume_pending = Some(percent);
        self.draw_network_popup(qh, RepaintReason::Pointer);
    }

    pub(crate) fn commit_quick_settings_volume(&mut self, qh: &QueueHandle<Self>) {
        if let Some(percent) = self.audio.quick_settings_volume_pending.take() {
            self.start_deck_audio(crate::audio::Flow::Out, crate::deck_mutation::AudioChange::Volume(percent));
            self.draw_network_popup(qh, RepaintReason::Pointer);
        }
    }

    pub(super) fn toggle_audio_popup(&mut self, reason: CommitReason) {
        if self.shared_popup.is_audio() {
            self.close_audio_popup(reason);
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

        self.audio.snapshot = crate::audio::AudioSnapshot::poll();
        self.place_popup(Popup::Shared);
        self.shared_popup = SharedPopup::Audio;
        crate::bar_place::popup(&self.surfaces.network.layer, crate::bar_place::Along::Right(crate::AUDIO_POPUP_RIGHT_MARGIN));
        self.surfaces.network.layer.set_exclusive_zone(0);
        self.surfaces.network.layer.set_size(
            crate::popup_surface_w(crate::AUDIO_POPUP_WIDTH),
            crate::popup_surface_h(crate::AUDIO_POPUP_HEIGHT),
        );
        self.surfaces
            .network
            .layer
            .set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
        self.audio.popup_width = crate::popup_surface_w(crate::AUDIO_POPUP_WIDTH);
        self.audio.popup_height = crate::popup_surface_h(crate::AUDIO_POPUP_HEIGHT);
        self.audio.dirty = true;
        if !self.surfaces.network.configured {
            self.surfaces.network.layer.commit();
        }
        tracing::debug!(
            "toggle_audio_popup: open_after={} configured={} size={}x{} keyboard_focus={:?}",
            self.shared_popup.is_audio(),
            self.surfaces.network.configured,
            self.audio.popup_width,
            self.audio.popup_height,
            self.seat.keyboard_focus
        );
    }

    pub(crate) fn close_audio_popup(&mut self, reason: CommitReason) -> bool {
        if !self.shared_popup.is_audio() {
            return false;
        }
        self.shared_popup = SharedPopup::None;
        self.audio.volume_dragging = false;
        self.surfaces
            .network
            .layer
            .set_keyboard_interactivity(KeyboardInteractivity::OnDemand);
        self.unmap_audio_popup(reason);
        tracing::debug!(
            "close_audio_popup: open_after={} configured={} keyboard_focus={:?}",
            self.shared_popup.is_audio(),
            self.surfaces.network.configured,
            self.seat.keyboard_focus
        );
        true
    }

    /// Show (or refresh) the volume over the lower edge for a moment; what
    /// shows it already is only drawn anew. Never grabs keyboard focus.
    pub(crate) fn show_volume_osd(&mut self, qh: &QueueHandle<Self>) {
        if self.side_panel_open() {
            self.draw_network_popup(qh, RepaintReason::Ipc);
        } else if self.shared_popup.is_audio() {
            self.draw_audio_popup(qh, RepaintReason::Ipc);
        } else if !self.sound_page_open() {
            self.show_osd(qh, SharedPopup::VolumeOsd);
        }
    }

    fn sound_page_open(&self) -> bool {
        self.launcher.state.open
            && self.launcher.settings_open
            && self.effective_settings_category() == crate::settings_view::SettingsCategory::Sound
    }

    /// The volume was changed elsewhere: on the headphones, in a program.
    /// An open menu stays; the person is choosing something.
    pub(crate) fn volume_changed_elsewhere(&mut self, qh: &QueueHandle<Self>) {
        if !self.shared_popup.is_status_notifier_menu() && !self.shared_popup.is_network() {
            self.show_volume_osd(qh);
        }
    }

    /// The microphone went off or on, by its key or in a program. Where its
    /// state is in view already, or a menu is open, nothing comes on top.
    pub(crate) fn microphone_switched(&mut self, qh: &QueueHandle<Self>) {
        let seen = self.side_panel_open() || self.shared_popup.is_audio() || self.sound_page_open();
        if !seen && !self.shared_popup.is_status_notifier_menu() && !self.shared_popup.is_network()
        {
            self.show_osd(qh, SharedPopup::MicrophoneOsd);
        }
    }

    /// The volume under the pointer while the display shows one.
    pub(crate) fn osd_volume_at(&self, x: f64) -> Option<u8> {
        match self.shared_popup {
            SharedPopup::VolumeOsd => crate::volume_osd::volume_at(x),
            _ => None,
        }
    }

    /// Show the OSD with a power-profile name (Eco/Standard/Full). Reuses the
    /// volume OSD surface and its auto-hide timer.
    pub(crate) fn show_power_profile_osd(&mut self, qh: &QueueHandle<Self>, label: String) {
        self.show_osd(qh, SharedPopup::PowerProfileOsd(label));
    }

    fn show_osd(&mut self, qh: &QueueHandle<Self>, osd: SharedPopup) {
        debug_assert!(osd.is_osd());
        if !self.shared_popup.is_osd() {
            // The tray menu goes too: the OSD takes the layer over.
            self.close_shared_popup(CommitReason::Input);
        }
        self.audio.osd_hide_at = Some(
            std::time::Instant::now()
                + std::time::Duration::from_millis(crate::VOLUME_OSD_VISIBLE_MS),
        );
        let mapped = self.shared_popup.is_osd();
        self.shared_popup = osd;
        // Only now does the timer know that an OSD waits to be hidden.
        self.reschedule_tick();
        let moved = self.place_popup(Popup::Shared);
        if mapped && !moved {
            // Already mapped there: just refresh the content and the timer.
            self.draw_volume_osd(qh, RepaintReason::Pointer);
            return;
        }
        self.surfaces.network.layer.set_anchor(Anchor::BOTTOM);
        self.surfaces
            .network
            .layer
            .set_margin(0, 0, crate::VOLUME_OSD_BOTTOM_MARGIN, 0);
        self.surfaces.network.layer.set_exclusive_zone(0);
        self.surfaces.network.layer.set_size(
            crate::popup_surface_w(crate::VOLUME_OSD_WIDTH),
            crate::popup_surface_h(crate::VOLUME_OSD_HEIGHT),
        );
        self.surfaces
            .network
            .layer
            .set_keyboard_interactivity(KeyboardInteractivity::None);
        self.audio.osd_width = crate::popup_surface_w(crate::VOLUME_OSD_WIDTH);
        self.audio.osd_height = crate::popup_surface_h(crate::VOLUME_OSD_HEIGHT);
        if !self.surfaces.network.configured {
            self.surfaces.network.layer.commit();
        }
        self.draw_volume_osd(qh, RepaintReason::Pointer);
    }

    pub(crate) fn close_volume_osd(&mut self, reason: CommitReason) {
        if !self.shared_popup.is_osd() {
            return;
        }
        self.shared_popup = SharedPopup::None;
        self.audio.osd_hide_at = None;
        self.audio.volume_dragging = false;
        crate::wayland::render::unmap_layer_surface(
            &self.surfaces.network.layer,
            smithay_client_toolkit::shell::wlr_layer::Layer::Overlay,
        );
        self.surfaces.network.configured = false;
        let _ = reason;
    }

    /// Apply a volume picked by dragging the OSD slider: set the mixer, update
    /// the snapshot optimistically, reset the auto-hide timer, and redraw.
    pub(crate) fn apply_osd_volume(&mut self, qh: &QueueHandle<Self>, percent: u8) {
        crate::audio::set_volume(crate::audio::Flow::Out, percent);
        if let Some(device) = self.audio.snapshot.default_output.as_mut() {
            device.volume_percent = Some(percent);
        }
        self.audio.osd_hide_at = Some(
            std::time::Instant::now()
                + std::time::Duration::from_millis(crate::VOLUME_OSD_VISIBLE_MS),
        );
        self.reschedule_tick();
        self.draw_volume_osd(qh, RepaintReason::Pointer);
        self.draw_panel(qh, RepaintReason::Pointer);
    }

    pub(crate) fn open_status_notifier_menu(
        &mut self,
        qh: &QueueHandle<Self>,
        menu_state: status_notifier::StatusNotifierMenuState,
    ) {
        let entries = menu_state.menu.display_entries();
        self.open_bar_menu(
            qh,
            TrayMenu {
                of: super::shared_popup::MenuOf::Tray {
                    service: menu_state.service,
                    menu_path: menu_state.menu_path,
                },
                title: menu_state.title,
                entries,
                along: crate::bar_place::Along::Right(crate::SNI_MENU_RIGHT_MARGIN),
                hovered: None,
            },
        );
    }

    /// Show a menu of the bar on the shared layer.
    fn open_bar_menu(&mut self, qh: &QueueHandle<Self>, menu: TrayMenu) {
        if self.launcher.state.open {
            self.launcher.state.close();
            self.surfaces
                .launcher
                .layer
                .set_keyboard_interactivity(KeyboardInteractivity::OnDemand);
            self.unmap_launcher(CommitReason::Input);
        }
        if self.calendar.open {
            self.close_calendar_popup(CommitReason::Input);
        }
        if self.workspace_popup.open {
            self.close_workspace_popup(CommitReason::Input);
        }
        // Another item's menu is replaced in place; anything else on the
        // shared layer is closed first.
        if !self.shared_popup.is_status_notifier_menu() {
            self.close_shared_popup(CommitReason::Input);
        }

        self.place_popup(Popup::Shared);
        let height = status_notifier_popup::menu_height(menu.entries.len());
        self.tray.menu_width = crate::popup_surface_w(status_notifier_popup::SNI_MENU_WIDTH);
        self.tray.menu_height = crate::popup_surface_h(height);
        crate::bar_place::popup(&self.surfaces.network.layer, menu.along);
        self.shared_popup = SharedPopup::StatusNotifierMenu(Box::new(menu));
        self.surfaces.network.layer.set_exclusive_zone(0);
        self.surfaces
            .network
            .layer
            .set_size(self.tray.menu_width, self.tray.menu_height);
        self.surfaces
            .network
            .layer
            .set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
        self.network.dirty = true;
        if !self.surfaces.network.configured {
            self.surfaces.network.layer.commit();
        }
        self.draw_status_notifier_menu(qh, RepaintReason::Ipc);
    }
}
