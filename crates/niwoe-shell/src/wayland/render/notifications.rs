impl NiwoeShell {
    pub(crate) fn draw_status_notifier_menu(
        &mut self,
        _qh: &QueueHandle<Self>,
        reason: RepaintReason,
    ) {
        if !self.status_notifier_menu_open || !self.network_configured {
            return;
        }
        let surface_w = self.status_notifier_menu_width;
        let surface_h = self.status_notifier_menu_height;
        let pad2 = 2 * crate::POPUP_SHADOW_PAD as u32;
        let card_w = surface_w.saturating_sub(pad2).max(1);
        let card_h = surface_h.saturating_sub(pad2).max(1);

        let mut card_buf = crate::render_scratch::bytes((card_w as usize) * (card_h as usize) * 4);
        {
            let mut painter = Painter::new(&mut card_buf, card_w as i32, card_h as i32);
            let title = self
                .status_notifier_menu
                .as_ref()
                .map(|m| m.service.rsplit('.').next().unwrap_or(m.service.as_str()))
                .unwrap_or("");
            status_notifier_popup::draw_status_notifier_menu(
                &mut painter,
                &self.font,
                &self.theme,
                title,
                &self.status_notifier_menu_entries,
                card_h,
            );
        }
        round_buffer_corners(
            &mut card_buf,
            card_w as usize,
            card_h as usize,
            crate::ui::tokens::surface_radius_from_config(
                &self.theme,
                niwoe_config::ThemeSurface::Popup,
            ),
        );

        let stride = buffer::shm_buffer_stride(surface_w);
        for attempt in 0..CANVAS_RETRY_ATTEMPTS {
            let buf = buffer::buffer_for(
                &mut self.pool,
                &mut self.network_buffer,
                surface_w,
                surface_h,
                stride,
            );
            let Some(buf) = buf else {
                warn!("SNI menu buffer unavailable: reason={:?}", reason);
                return;
            };
            let Some(canvas) = buf.canvas(&mut self.pool) else {
                self.network_buffer = None;
                if attempt + 1 < CANVAS_RETRY_ATTEMPTS {
                    continue;
                }
                warn!("SNI menu canvas unavailable after retry");
                return;
            };
            crate::popup_card::paint_card_with_shadow(
                canvas,
                surface_w,
                surface_h,
                card_w,
                card_h,
                &card_buf,
                crate::ui::tokens::surface_radius_from_config(
                    &self.theme,
                    niwoe_config::ThemeSurface::Popup,
                ),
            );
            self.glass.set(
                &mut self.glass_surfaces.network,
                super::glass::popup_card_shape(card_w, card_h, &self.theme),
            );
            if let Err(err) = buf.attach_to(self.network_layer.wl_surface()) {
                warn!("SNI menu buffer attach failed: {}", err);
                return;
            }
            self.network_layer
                .wl_surface()
                .damage_buffer(0, 0, surface_w as i32, surface_h as i32);
            self.network_layer.commit();
            self.network_dirty = false;
            return;
        }
    }

    pub(crate) fn unmap_status_notifier_menu(&mut self, reason: CommitReason) {
        debug!(
            "unmap_status_notifier_menu: reason={:?} open={} configured={} surface=network attach_none=true commit=true",
            reason, self.status_notifier_menu_open, self.network_configured
        );
        crate::wayland::render::unmap_layer_surface(
            &self.network_layer,
            smithay_client_toolkit::shell::wlr_layer::Layer::Overlay,
        );
        self.network_dirty = false;
        self.network_configured = false;
    }

    /// Paint the toasts or the history onto the notification surface.
    /// Only the cards are painted, blurred and take input.
    pub(crate) fn draw_notification_popup(
        &mut self,
        _qh: &QueueHandle<Self>,
        reason: RepaintReason,
    ) {
        if !self.notification_surface_wanted() || !self.notification_configured {
            return;
        }
        let width = self.notification_width;
        let height = self.notification_height;
        let Some(mut pixmap) = crate::render_scratch::pixmap(width, height) else {
            return;
        };
        let cards = crate::notification_view::draw(
            &mut pixmap.as_mut(),
            &self.notification_center,
            self.notification_history_open,
            std::time::Instant::now(),
            &self.theme,
            &mut self.notification_hits,
        );

        let stride = buffer::shm_buffer_stride(width);
        for attempt in 0..CANVAS_RETRY_ATTEMPTS {
            let buf = buffer::buffer_for(
                &mut self.pool,
                &mut self.notification_buffer,
                width,
                height,
                stride,
            );
            let Some(buf) = buf else {
                warn!("notification buffer unavailable: reason={:?}", reason);
                return;
            };
            let Some(canvas) = buf.canvas(&mut self.pool) else {
                self.notification_buffer = None;
                if attempt + 1 < CANVAS_RETRY_ATTEMPTS {
                    continue;
                }
                warn!("notification canvas unavailable after retry");
                return;
            };
            crate::panel_view::blit_rgba_to_argb(pixmap.data(), canvas);
            let radius = niwoe_tokens::Notifications::DEFAULT.card_radius;
            self.glass.set(
                &mut self.glass_surfaces.notification,
                cards.iter().map(|r| super::glass::GlassShape {
                    x: r.x,
                    y: r.y,
                    w: r.w,
                    h: r.h,
                    r: radius,
                }),
            );
            let surface = self.notification_layer.wl_surface();
            self.glass.set_input_region(surface, cards.iter());
            if let Err(err) = buf.attach_to(surface) {
                warn!("notification buffer attach failed: {}", err);
                return;
            }
            surface.damage_buffer(0, 0, width as i32, height as i32);
            self.notification_layer.commit();
            self.notification_mapped = true;
            self.notification_dirty = false;
            return;
        }
    }

    pub(crate) fn unmap_notification_popup(&mut self, reason: CommitReason) {
        debug!(
            "unmap_notification_popup: reason={:?} configured={} surface=notification attach_none=true commit=true",
            reason, self.notification_configured
        );
        crate::wayland::render::unmap_layer_surface(
            &self.notification_layer,
            smithay_client_toolkit::shell::wlr_layer::Layer::Overlay,
        );
        self.notification_mapped = false;
        self.notification_hits.clear();
        self.notification_dirty = false;
        // Unmapping resets a layer surface to its freshly created state
        // (wlr-layer-shell). Re-arm it right away so the next toast can map
        // after the configure that answers this commit; attaching a buffer to
        // the reset surface makes a strict compositor (niri) drop the client.
        configure_notification_layer(&self.notification_layer);
        self.notification_layer.commit();
        self.notification_configured = false;
    }

    fn write_panel_click_zones_snapshot(&mut self, width: u32, height: u32) {
        let zones: Vec<_> = self
            .panel_state
            .clicks
            .iter()
            .map(|zone| {
                serde_json::json!({
                    "id": zone.id.as_deref(),
                    "action": zone.action.test_name(),
                    "x": zone.rect.x,
                    "y": zone.rect.y,
                    "w": zone.rect.w,
                    "h": zone.rect.h,
                    "center_x": zone.rect.x + zone.rect.w / 2,
                    "center_y": zone.rect.y + zone.rect.h / 2,
                })
            })
            .collect();
        let payload = serde_json::json!({
            "surface": "panel",
            "width": width,
            "height": height,
            "zones": zones,
        });
        let Ok(snapshot) = serde_json::to_string_pretty(&payload) else {
            return;
        };
        if self.panel_click_zones_snapshot.as_deref() == Some(snapshot.as_str()) {
            return;
        }
        self.panel_click_zones_snapshot = Some(snapshot.clone());

        let runtime_dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".to_string());
        let path = std::path::Path::new(&runtime_dir).join("niwoe-panel-click-zones.json");
        let tmp_path = path.with_extension("json.tmp");
        if std::fs::write(&tmp_path, snapshot).is_ok() {
            let _ = std::fs::rename(tmp_path, path);
        }
    }
}

/// Anchor, margins and size of the toast surface; sent before every map.
pub(crate) fn configure_notification_layer(
    layer: &smithay_client_toolkit::shell::wlr_layer::LayerSurface,
) {
    use smithay_client_toolkit::shell::wlr_layer::Anchor;
    layer.set_anchor(Anchor::TOP | Anchor::RIGHT);
    layer.set_margin(
        crate::NOTIFICATION_TOP_MARGIN,
        crate::NOTIFICATION_RIGHT_MARGIN,
        0,
        0,
    );
    layer.set_size(crate::NOTIFICATION_WIDTH, crate::NOTIFICATION_HEIGHT);
    layer.set_exclusive_zone(0);
}
