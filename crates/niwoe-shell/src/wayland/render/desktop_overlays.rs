impl NiwoeShell {
    /// Size the drawn menu for whether the settings flyout is open. The
    /// layer covers the output, so this is only a repaint, never a resize.
    pub(crate) fn resize_desktop_menu_surface(&mut self, submenu_open: bool) {
        let n = crate::context_menu::desktop_item_list().len();
        let card_w = crate::context_menu::total_menu_width(submenu_open) as u32;
        let card_h = crate::context_menu::surface_height(n, submenu_open).max(1) as u32;
        self.desktop_menu_width = crate::popup_surface_w(card_w);
        self.desktop_menu_height = crate::popup_surface_h(card_h);
    }

    /// Where the drawn menu (card plus shadow pad) starts on the layer.
    pub(crate) fn desktop_menu_origin(&self) -> (i32, i32) {
        self.desktop_context_menu
            .as_ref()
            .map_or((0, 0), |menu| {
                let (top, left) = crate::popup_margin_at(menu.x, menu.y);
                (left, top)
            })
    }

    pub(crate) fn draw_desktop_menu(&mut self, _qh: &QueueHandle<Self>, reason: RepaintReason) {
        if !self.desktop_menu_open || !self.desktop_menu_configured {
            return;
        }
        let Some(menu) = self.desktop_context_menu.as_ref() else {
            return;
        };
        let surface_w = self.desktop_menu_width.max(1);
        let surface_h = self.desktop_menu_height.max(1);
        let (full_w, full_h) = self.desktop_menu_full;
        if full_w == 0 || full_h == 0 {
            return;
        }
        let origin = self.desktop_menu_origin();
        let pad2 = 2 * crate::POPUP_SHADOW_PAD as u32;
        let card_w = surface_w.saturating_sub(pad2).max(1);
        let card_h = surface_h.saturating_sub(pad2).max(1);

        let mut card_buf = crate::render_scratch::bytes((card_w as usize) * (card_h as usize) * 4);
        let items = crate::context_menu::desktop_item_list();
        let mut panels = vec![Rect {
            x: 0,
            y: 0,
            w: crate::context_menu::MENU_WIDTH,
            h: crate::context_menu::menu_height(items.len()),
        }];
        if menu.submenu_open {
            panels.push(Rect {
                x: crate::context_menu::MENU_WIDTH + crate::context_menu::SUBMENU_GAP,
                y: 0,
                w: crate::context_menu::SUBMENU_WIDTH,
                h: crate::context_menu::submenu_height(),
            });
        }
        let local = crate::context_menu::DesktopContextMenuState {
            x: 0,
            y: 0,
            hover_idx: menu.hover_idx,
            submenu_open: menu.submenu_open,
            submenu_hover_idx: menu.submenu_hover_idx,
        };
        crate::context_menu::draw_desktop_overlay(
            &mut card_buf,
            card_w,
            card_h,
            &local,
            &items,
            &self.theme,
        );
        if self.theme.decorations.glass && self.theme.decorations.glass_blur {
            let border = self.theme.colors.border;
            let border_alpha =
                (self.theme.decorations.glass_frame_alpha.clamp(0.0, 1.0) * 255.0) as u8;
            let border = niwoe_config::Color::rgba(border.r, border.g, border.b, border_alpha);
            for panel in &panels {
                crate::popup_card::draw_glass_card_border_in_rect_with_color(
                    &mut card_buf,
                    card_w as i32,
                    card_h as i32,
                    *panel,
                    border,
                    crate::ui::tokens::surface_radius_from_config(
                        &self.theme,
                        niwoe_config::ThemeSurface::Popup,
                    ),
                );
            }
        }

        let mut menu_px =
            crate::render_scratch::bytes((surface_w as usize) * (surface_h as usize) * 4);
        crate::popup_card::paint_card_panels_with_shadow(
            &mut menu_px,
            surface_w,
            surface_h,
            card_w,
            card_h,
            &card_buf,
            &panels,
            &self.theme,
        );
        let stride = buffer::shm_buffer_stride(full_w);
        for attempt in 0..CANVAS_RETRY_ATTEMPTS {
            let buf = buffer::buffer_for(
                &mut self.pool,
                &mut self.desktop_menu_buffer,
                full_w,
                full_h,
                stride,
            );
            let Some(buf) = buf else {
                warn!("desktop menu buffer unavailable: reason={:?}", reason);
                return;
            };
            let Some(canvas) = buf.canvas(&mut self.pool) else {
                self.desktop_menu_buffer = None;
                if attempt + 1 < CANVAS_RETRY_ATTEMPTS {
                    continue;
                }
                warn!("desktop menu canvas unavailable after retry");
                return;
            };
            canvas.fill(0);
            blit_at(canvas, full_w, full_h, &menu_px, surface_w, surface_h, origin);
            self.glass.set(
                &mut self.glass_surfaces.desktop_menu,
                super::glass::popup_shapes(&panels, &self.theme).map(|mut shape| {
                    shape.x += origin.0;
                    shape.y += origin.1;
                    shape
                }),
            );
            if let Err(err) = buf.attach_to(self.desktop_menu_layer.wl_surface()) {
                warn!("desktop menu buffer attach failed: {}", err);
                return;
            }
            self.desktop_menu_layer.wl_surface().damage_buffer(
                0,
                0,
                full_w as i32,
                full_h as i32,
            );
            self.desktop_menu_layer.commit();
            return;
        }
    }

    /// Close the desktop menu, if open.
    pub(crate) fn close_desktop_menu(&mut self) {
        if !self.desktop_menu_open && self.desktop_context_menu.is_none() {
            return;
        }
        self.desktop_context_menu = None;
        self.desktop_menu_open = false;
        self.unmap_desktop_menu(CommitReason::Input);
    }

    pub(crate) fn unmap_desktop_menu(&mut self, _reason: CommitReason) {
        // Re-assert a valid, anchored, non-zero size *before* committing the
        // null buffer. Hiding the menu often coincides with a re-arrange (e.g.
        // the "Launcher öffnen" item opens the fullscreen launcher), and during
        // that arrange smithay can see this single-anchored (TOP|LEFT) surface
        // with a 0 width and post a protocol error that tears down the whole
        // shell. Keeping anchor+size valid on the unmap commit prevents it.
        // Also reset to base dimensions so any spurious configure that fires
        // after unmap does not re-assert an old expanded (submenu-open) width.
        use smithay_client_toolkit::shell::wlr_layer::Anchor;
        let base_card_w = crate::context_menu::MENU_WIDTH as u32;
        let base_card_h =
            crate::context_menu::menu_height(crate::context_menu::desktop_item_list().len()).max(1)
                as u32;
        let base_w = crate::popup_surface_w(base_card_w);
        let base_h = crate::popup_surface_h(base_card_h);
        self.desktop_menu_width = base_w;
        self.desktop_menu_height = base_h;
        self.desktop_menu_layer
            .set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
        self.desktop_menu_layer.set_size(0, 0);
        crate::wayland::render::unmap_layer_surface(
            &self.desktop_menu_layer,
            smithay_client_toolkit::shell::wlr_layer::Layer::Overlay,
        );
        // An unmapped layer surface starts over: no buffer until niri has
        // configured it again (see the open path).
        self.desktop_menu_configured = false;
    }

    pub(crate) fn draw_wifi_modal(&mut self, _qh: &QueueHandle<Self>, reason: RepaintReason) {
        if !self.wifi_modal_open || !self.wifi_modal_configured {
            return;
        }
        let width = crate::wifi_password_modal::MODAL_WIDTH as u32;
        let height = crate::wifi_password_modal::MODAL_HEIGHT as u32;
        let ssid = self.wifi_password_prompt.clone().unwrap_or_default();
        let pw_len = self.wifi_password_input.chars().count();
        let stride = buffer::shm_buffer_stride(width);
        for attempt in 0..CANVAS_RETRY_ATTEMPTS {
            let buf = buffer::buffer_for(
                &mut self.pool,
                &mut self.wifi_modal_buffer,
                width,
                height,
                stride,
            );
            let Some(buf) = buf else {
                warn!("wifi modal buffer unavailable: reason={:?}", reason);
                return;
            };
            let Some(canvas) = buf.canvas(&mut self.pool) else {
                self.wifi_modal_buffer = None;
                if attempt + 1 < CANVAS_RETRY_ATTEMPTS {
                    continue;
                }
                warn!("wifi modal canvas unavailable after retry");
                return;
            };
            canvas.fill(0);
            crate::wifi_password_modal::draw_wifi_password_modal(
                canvas,
                width,
                height,
                &ssid,
                pw_len,
                self.wifi_modal_hover,
                &self.theme,
            );
            self.glass.set(
                &mut self.glass_surfaces.wifi_modal,
                std::iter::once(super::glass::GlassShape {
                    x: 0,
                    y: 0,
                    w: width as i32,
                    h: height as i32,
                    r: crate::ui::tokens::surface_radius_from_config(
                        &self.theme,
                        niwoe_config::ThemeSurface::Modal,
                    ),
                }),
            );
            if let Err(err) = buf.attach_to(self.wifi_modal_layer.wl_surface()) {
                warn!("wifi modal buffer attach failed: {}", err);
                return;
            }
            self.wifi_modal_layer
                .wl_surface()
                .damage_buffer(0, 0, width as i32, height as i32);
            self.wifi_modal_layer.commit();
            return;
        }
    }

    pub(crate) fn unmap_wifi_modal(&mut self, _reason: CommitReason) {
        // Keep a valid anchored size on the unmap commit (same protocol-safety
        // reasoning as unmap_consent).
        self.wifi_modal_layer.set_size(
            crate::wifi_password_modal::MODAL_WIDTH as u32,
            crate::wifi_password_modal::MODAL_HEIGHT as u32,
        );
        crate::wayland::render::unmap_layer_surface(
            &self.wifi_modal_layer,
            smithay_client_toolkit::shell::wlr_layer::Layer::Overlay,
        );
        // An unmapped layer surface starts over: no buffer until niri has
        // configured it again (see the open path).
        self.wifi_modal_configured = false;
    }
}

/// Copy the `w`x`h` pixels of `src` into the `dst_w`x`dst_h` canvas at
/// `origin`, clipped to the canvas.
fn blit_at(dst: &mut [u8], dst_w: u32, dst_h: u32, src: &[u8], w: u32, h: u32, origin: (i32, i32)) {
    let (ox, oy) = origin;
    let x0 = ox.max(0);
    let x1 = (ox + w as i32).min(dst_w as i32);
    if x1 <= x0 {
        return;
    }
    for row in 0..h as i32 {
        let y = oy + row;
        if y < 0 || y >= dst_h as i32 {
            continue;
        }
        let s = ((row * w as i32 + (x0 - ox)) * 4) as usize;
        let d = ((y * dst_w as i32 + x0) * 4) as usize;
        let n = ((x1 - x0) * 4) as usize;
        dst[d..d + n].copy_from_slice(&src[s..s + n]);
    }
}
