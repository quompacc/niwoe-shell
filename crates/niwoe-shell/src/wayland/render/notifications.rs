impl NiwoeShell {
    pub(crate) fn draw_status_notifier_menu(
        &mut self,
        _qh: &QueueHandle<Self>,
        reason: RepaintReason,
    ) {
        if !self.surfaces.network.configured {
            return;
        }
        let Some(menu) = self.shared_popup.status_notifier_menu() else {
            return;
        };
        let _scale = self.surfaces.network.enter();
        let surface_w = self.tray.menu_width;
        let surface_h = self.tray.menu_height;
        let pad2 = 2 * crate::POPUP_SHADOW_PAD as u32;
        let card_w = surface_w.saturating_sub(pad2).max(1);
        let card_h = surface_h.saturating_sub(pad2).max(1);

        let mut card_buf = crate::render_scratch::canvas(card_w, card_h);
        {
            let mut painter = Painter::new(&mut card_buf, card_w as i32, card_h as i32);
            let title = menu.title.as_str();
            status_notifier_popup::draw_status_notifier_menu(
                &mut painter,
                &self.font,
                &self.theme,
                title,
                &menu.entries,
                menu.hovered,
                card_h,
            );
        }
        if !self.present_popup_card(
            CardSurface::Shared,
            "SNI menu",
            reason,
            &mut card_buf,
            (card_w, card_h),
            (surface_w, surface_h),
        ) {
            return;
        }
        self.network.dirty = false;
    }

    pub(crate) fn unmap_status_notifier_menu(&mut self, reason: CommitReason) {
        debug!(
            "unmap_status_notifier_menu: reason={:?} open={} configured={} surface=network attach_none=true commit=true",
            reason, self.shared_popup.is_status_notifier_menu(), self.surfaces.network.configured
        );
        crate::wayland::render::unmap_layer_surface(
            &self.surfaces.network.layer,
            smithay_client_toolkit::shell::wlr_layer::Layer::Overlay,
        );
        self.network.dirty = false;
        self.surfaces.network.configured = false;
    }

    /// Paint the toasts or the history onto the notification surface.
    /// Only the cards are painted, blurred and take input.
    pub(crate) fn draw_notification_popup(
        &mut self,
        _qh: &QueueHandle<Self>,
        reason: RepaintReason,
    ) {
        if !self.notification_surface_wanted() || !self.surfaces.notification.configured {
            return;
        }
        let _scale = self.surfaces.notification.enter();
        let width = self.surfaces.notification.width;
        let height = self.surfaces.notification.height;
        let Some(mut pixmap) = crate::render_scratch::pixmap(width, height) else {
            return;
        };
        let cards = crate::notification_view::draw(
            &mut pixmap.as_mut(),
            &self.notifications.center,
            self.notifications.history_open,
            self.notifications.focus,
            std::time::Instant::now(),
            &self.theme,
            &mut self.notifications.hits,
        );

        for attempt in 0..CANVAS_RETRY_ATTEMPTS {
            let buf = buffer::buffer_for(
                &mut self.pool,
                &mut self.surfaces.notification.buffer,
                width,
                height,
            );
            let Some(buf) = buf else {
                warn!("notification buffer unavailable: reason={:?}", reason);
                return;
            };
            let Some(canvas) = buf.canvas(&mut self.pool) else {
                self.surfaces.notification.buffer = None;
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
            let surface = self.surfaces.notification.layer.wl_surface();
            self.glass.set_input_region(surface, cards.iter());
            if let Err(err) = buf.attach_to(surface) {
                warn!("notification buffer attach failed: {}", err);
                return;
            }
            let end = cards.iter().map(|r| r.y + r.h).max().unwrap_or(height as i32);
            crate::bar_place::notifications(
                &self.surfaces.notification.layer,
                height as i32 - end,
            );
            self.surfaces.notification.show(width, height);
            self.surfaces.notification.layer.commit();
            self.notifications.mapped = true;
            self.notifications.dirty = false;
            return;
        }
    }

    pub(crate) fn unmap_notification_popup(&mut self, reason: CommitReason) {
        debug!(
            "unmap_notification_popup: reason={:?} configured={} surface=notification attach_none=true commit=true",
            reason, self.surfaces.notification.configured
        );
        crate::wayland::render::unmap_layer_surface(
            &self.surfaces.notification.layer,
            smithay_client_toolkit::shell::wlr_layer::Layer::Overlay,
        );
        self.notifications.mapped = false;
        self.notifications.hits.clear();
        self.notifications.dirty = false;
        // Unmapping resets a layer surface to its freshly created state
        // (wlr-layer-shell). Re-arm it right away so the next toast can map
        // after the configure that answers this commit; attaching a buffer to
        // the reset surface makes a strict compositor (niri) drop the client.
        configure_notification_layer(&self.surfaces.notification.layer);
        self.surfaces.notification.layer.commit();
        self.surfaces.notification.configured = false;
    }
}

/// Anchor, margins and size of the toast surface; sent before every map.
pub(crate) fn configure_notification_layer(
    layer: &crate::wayland::zoomed_layer::ZoomedLayer,
) {
    crate::bar_place::notifications(layer, 0);
    layer.set_size(crate::NOTIFICATION_WIDTH, crate::NOTIFICATION_HEIGHT);
    layer.set_exclusive_zone(0);
}
