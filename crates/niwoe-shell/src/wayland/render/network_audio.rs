impl NiwoeShell {
    pub(crate) fn draw_network_popup(&mut self, _qh: &QueueHandle<Self>, reason: RepaintReason) {
        if !self.shared_popup.is_network() || !self.surfaces.network.configured {
            return;
        }
        let draw_started = std::time::Instant::now();
        let _scale = self.surfaces.network.enter();
        let surface_w = self.surfaces.network.width;
        let surface_h = self.surfaces.network.height;
        let card_w = NETWORK_POPUP_WIDTH;

        let active_workspace = self.panel_active_workspace();
        let workspace_name = self
            .workspace_popup
            .state
            .entries
            .iter()
            .find(|entry| entry.workspace == active_workspace)
            .map(crate::hub_state::workspace_title)
            .unwrap_or_else(|| t!("Workspace {number}", number = active_workspace));

        let popup_state = network_popup::NetworkPopupState {
            session: self.bar.session_menu,
            network: self.network.controller.state(),
            audio: &self.audio.snapshot,
            volume_preview: self.audio.quick_settings_volume_pending,
            audio_status: self.deck_mutation.audio.status,
            power_status: self.deck_mutation.power.status,
            bluetooth: &self.network.bluetooth,
            bluetooth_pending: !self.network.bluetooth.adapter_present
                && self
                .settings
                .refresh_inflight
                .contains(&crate::settings_view::SettingsCategory::Bluetooth),
            power_profile: self.power.profile,
            workspace_name: &workspace_name,
            armed: self.power.armed.as_ref().map(|(id, _)| id.as_str()),
            can_suspend: self.power.session.can_suspend,
            restart: self.power.session.restart.as_ref(),
            active_tab: self.network.popup_tab,
            wifi_networks: &self.network.wifi_networks,
            wifi_refresh_pending: self
                .settings
                .refresh_inflight
                .contains(&crate::settings_view::SettingsCategory::Network),
        };
        let card_h = popup_state.card_height();
        // The surface fits the tallest menu; this one may be shorter.
        crate::bar_place::popup_with_rest(
            &self.surfaces.network.layer,
            crate::bar_place::Along::Right(crate::NETWORK_POPUP_RIGHT_MARGIN),
            crate::NETWORK_POPUP_HEIGHT as i32 - card_h as i32,
        );
        let mut card_buf = crate::render_scratch::canvas(card_w, card_h);
        {
            let mut painter = Painter::new(&mut card_buf, card_w as i32, card_h as i32);
            network_popup::draw_network_popup(&mut painter, &self.font, &self.theme, &popup_state);
        }
        let card_elapsed = draw_started.elapsed();
        if !self.present_popup_card(
            CardSurface::Shared,
            "network popup",
            reason,
            &mut card_buf,
            (card_w, card_h),
            (surface_w, surface_h),
        ) {
            return;
        }
        let total_elapsed = draw_started.elapsed();
        if total_elapsed >= std::time::Duration::from_millis(50) {
            tracing::warn!(
                ?reason,
                card_ms = card_elapsed.as_millis(),
                total_ms = total_elapsed.as_millis(),
                "slow system deck draw"
            );
        }
        self.network.dirty = false;
    }

    pub(crate) fn unmap_network_popup(&mut self, reason: CommitReason) {
        debug!(
            "unmap_network_popup: reason={:?} open={} configured={} surface=network attach_none=true commit=true",
            reason, self.shared_popup.is_network(), self.surfaces.network.configured
        );
        crate::wayland::render::unmap_layer_surface(
            &self.surfaces.network.layer,
            smithay_client_toolkit::shell::wlr_layer::Layer::Overlay,
        );
        self.network.dirty = false;
        // network_layer is shared with audio and SNI popups. After unmap we
        // must wait for a fresh configure before committing another buffer,
        // otherwise the next popup re-attaches into a half-mapped surface and
        // the compositor disconnects us with a layer-shell protocol error.
        self.surfaces.network.configured = false;
    }

    pub(crate) fn draw_audio_popup(&mut self, _qh: &QueueHandle<Self>, reason: RepaintReason) {
        if !self.shared_popup.is_audio() || !self.surfaces.network.configured {
            return;
        }
        let _scale = self.surfaces.network.enter();
        let surface_w = self.audio.popup_width;
        let surface_h = self.audio.popup_height;
        let card_w = AUDIO_POPUP_WIDTH;
        let card_h = AUDIO_POPUP_HEIGHT;

        let mut card_buf = crate::render_scratch::canvas(card_w, card_h);
        {
            let mut painter = Painter::new(&mut card_buf, card_w as i32, card_h as i32);
            audio_popup::draw_audio_popup(
                &mut painter,
                &self.font,
                &self.theme,
                &self.audio.snapshot,
            );
        }
        if !self.present_popup_card(
            CardSurface::Shared,
            "audio popup",
            reason,
            &mut card_buf,
            (card_w, card_h),
            (surface_w, surface_h),
        ) {
            return;
        }
        self.audio.dirty = false;
    }

    pub(crate) fn draw_volume_osd(&mut self, _qh: &QueueHandle<Self>, reason: RepaintReason) {
        if !self.shared_popup.is_osd() || !self.surfaces.network.configured {
            return;
        }
        let _scale = self.surfaces.network.enter();
        let surface_w = self.audio.osd_width;
        let surface_h = self.audio.osd_height;
        let card_w = crate::VOLUME_OSD_WIDTH;
        let card_h = crate::VOLUME_OSD_HEIGHT;

        let mut card_buf = crate::render_scratch::canvas(card_w, card_h);
        {
            let mut painter = Painter::new(&mut card_buf, card_w as i32, card_h as i32);
            if let Some(label) = self.shared_popup.osd_label() {
                audio_popup::draw_text_osd(
                    &mut painter,
                    &self.font,
                    &self.theme,
                    t!("Power profile"),
                    label,
                );
            } else {
                audio_popup::draw_volume_osd(
                    &mut painter,
                    &self.font,
                    &self.theme,
                    &self.audio.snapshot,
                );
            }
        }
        self.present_popup_card(
            CardSurface::Shared,
            "volume osd",
            reason,
            &mut card_buf,
            (card_w, card_h),
            (surface_w, surface_h),
        );
    }

    /// The name of the taskbar button under the pointer.
    pub(crate) fn draw_hint(&mut self, reason: RepaintReason) {
        let crate::wayland::shared_popup::SharedPopup::Hint(hint) = &self.shared_popup else {
            return;
        };
        let _scale = self.surfaces.network.enter();
        let size = (hint.width, niwoe_tokens::Taskbar::DEFAULT.hint_height as u32);
        let mut card = crate::render_scratch::canvas(size.0, size.1);
        let mut painter = Painter::new(&mut card, size.0 as i32, size.1 as i32);
        audio_popup::draw_hint(&mut painter, &self.font, &self.theme, &hint.label, size);
        let surface = (
            crate::popup_surface_w(size.0),
            crate::popup_surface_h(size.1),
        );
        self.present_popup_card(CardSurface::Shared, "hint", reason, &mut card, size, surface);
    }

    pub(crate) fn unmap_audio_popup(&mut self, reason: CommitReason) {
        debug!(
            "unmap_audio_popup: reason={:?} open={} configured={} surface=network attach_none=true commit=true",
            reason, self.shared_popup.is_audio(), self.surfaces.network.configured
        );
        crate::wayland::render::unmap_layer_surface(
            &self.surfaces.network.layer,
            smithay_client_toolkit::shell::wlr_layer::Layer::Overlay,
        );
        self.audio.dirty = false;
        self.surfaces.network.configured = false;
    }
}
