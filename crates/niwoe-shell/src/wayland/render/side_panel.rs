impl NiwoeShell {
    /// Paint the side panel at the size niri gave it.
    fn draw_side_panel(&mut self, reason: RepaintReason) {
        let _scale = self.surfaces.network.enter();
        let (width, height) = (self.surfaces.network.width, self.surfaces.network.height);
        let Some(mut pixmap) = crate::render_scratch::pixmap(width, height) else {
            return;
        };
        let date = super::time::long_date();
        let radius = crate::bar_place::side_panel_radius();
        let refreshing = &self.settings.refresh_inflight;
        let pending = |category| refreshing.contains(&category);
        let view = crate::side_panel::View {
            date: &date,
            network: self.network.controller.state(),
            wifi: &self.network.wifi_networks,
            wifi_pending: pending(crate::settings_view::SettingsCategory::Network),
            audio: &self.audio.snapshot,
            volume_preview: self.audio.quick_settings_volume_pending,
            audio_status: self.deck_mutation.audio.status,
            bluetooth: &self.network.bluetooth,
            bluetooth_pending: pending(crate::settings_view::SettingsCategory::Bluetooth),
            power_profile: self.power.profile,
            power_status: self.deck_mutation.power.status,
            dark: self.dark_mode(),
            recording: self.capture.recording_seconds().is_some(),
            center: &self.notifications.center,
            now: std::time::Instant::now(),
        };
        crate::side_panel::draw(
            &mut pixmap.as_mut(),
            (width as i32, height as i32),
            radius,
            &self.theme,
            &view,
            &mut self.side,
        );

        for attempt in 0..CANVAS_RETRY_ATTEMPTS {
            let slot = &mut self.surfaces.network;
            let Some(buf) = buffer::buffer_for(&mut self.pool, &mut slot.buffer, width, height)
            else {
                warn!("side panel buffer unavailable: reason={:?}", reason);
                return;
            };
            let Some(canvas) = buf.canvas(&mut self.pool) else {
                slot.buffer = None;
                if attempt + 1 < CANVAS_RETRY_ATTEMPTS {
                    continue;
                }
                warn!("side panel canvas unavailable after retry");
                return;
            };
            crate::panel_view::blit_rgba_to_argb(pixmap.data(), canvas);
            let shape = super::glass::GlassShape {
                x: 0,
                y: 0,
                w: width as i32,
                h: height as i32,
                r: radius,
            };
            let glass = &mut self.glass_surfaces.network;
            self.glass.set(glass, std::iter::once(shape));
            if let Err(err) = buf.attach_to(slot.layer.wl_surface()) {
                warn!("side panel buffer attach failed: {}", err);
                return;
            }
            slot.show(width, height);
            slot.layer.commit();
            self.network.dirty = false;
            return;
        }
    }
}
