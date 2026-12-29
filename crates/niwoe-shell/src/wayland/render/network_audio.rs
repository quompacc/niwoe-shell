impl NiwoeShell {
    /// The side panel or, from the power button, the session menu.
    pub(crate) fn draw_network_popup(&mut self, _qh: &QueueHandle<Self>, reason: RepaintReason) {
        if !self.shared_popup.is_network() || !self.surfaces.network.configured {
            return;
        }
        if !self.bar.session_menu {
            self.draw_side_panel(reason);
            return;
        }
        let _scale = self.surfaces.network.enter();
        let surface = (self.surfaces.network.width, self.surfaces.network.height);
        let state = crate::session_menu::SessionState {
            armed: self.power.armed.as_ref().map(|(id, _)| id.as_str()),
            can_suspend: self.power.session.can_suspend,
            restart: self.power.session.restart.as_ref(),
        };
        let card = (NETWORK_POPUP_WIDTH, crate::session_menu::card_height(&state));
        // The surface fits the taller menu, with the restart note.
        crate::bar_place::popup_with_rest(
            &self.surfaces.network.layer,
            crate::bar_place::Along::Right(crate::NETWORK_POPUP_RIGHT_MARGIN),
            crate::NETWORK_POPUP_HEIGHT as i32 - card.1 as i32,
        );
        let mut card_buf = crate::render_scratch::canvas(card.0, card.1);
        let mut painter = Painter::new(&mut card_buf, card.0 as i32, card.1 as i32);
        crate::session_menu::draw(&mut painter, &self.theme, &state);
        if self.present_popup_card(
            CardSurface::Shared,
            "session menu",
            reason,
            &mut card_buf,
            card,
            surface,
        ) {
            self.network.dirty = false;
        }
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
        self.tell_previews();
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
            } else if matches!(
                self.shared_popup,
                crate::wayland::shared_popup::SharedPopup::MicrophoneOsd
            ) {
                crate::volume_osd::draw_microphone(
                    &mut painter,
                    &self.theme,
                    &self.audio.snapshot,
                );
            } else {
                crate::volume_osd::draw(&mut painter, &self.theme, &self.audio.snapshot);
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

    /// The windows of the program under the pointer. Their pictures are
    /// laid on the card by the compositor.
    pub(crate) fn draw_preview(&mut self, reason: RepaintReason) {
        let Some(preview) = self.shared_popup.preview() else {
            return;
        };
        let _scale = self.surfaces.network.enter();
        let size = preview.size();
        let mut card = crate::render_scratch::canvas(size.0, size.1);
        let mut painter = Painter::new(&mut card, size.0 as i32, size.1 as i32);
        crate::task_preview::draw(&mut painter, &self.font, &self.theme, preview);
        let surface = (
            crate::popup_surface_w(size.0),
            crate::popup_surface_h(size.1),
        );
        self.present_popup_card(CardSurface::Shared, "preview", reason, &mut card, size, surface);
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
