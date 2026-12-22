impl NiwoeShell {
    /// Size the drawn menu for whether the settings flyout is open. The
    /// layer covers the output, so this is only a repaint, never a resize.
    pub(crate) fn resize_desktop_menu_surface(&mut self, submenu_open: bool) {
        let n = crate::context_menu::desktop_item_list().len();
        let card_w = crate::context_menu::total_menu_width(submenu_open) as u32;
        let card_h = crate::context_menu::surface_height(n, submenu_open).max(1) as u32;
        self.surfaces.desktop_menu.width = crate::popup_surface_w(card_w);
        self.surfaces.desktop_menu.height = crate::popup_surface_h(card_h);
    }

    /// Where the drawn menu (card plus shadow pad) starts on the layer.
    pub(crate) fn desktop_menu_origin(&self) -> (i32, i32) {
        self.desktop_menu.context
            .as_ref()
            .map_or((0, 0), |menu| {
                let (top, left) = crate::popup_margin_at(menu.x, menu.y);
                (left, top)
            })
    }

    pub(crate) fn draw_desktop_menu(&mut self, _qh: &QueueHandle<Self>, reason: RepaintReason) {
        let Some(frame) = self.desktop_menu_frame() else {
            return;
        };
        let Some(menu) = self.desktop_menu.context.as_ref() else {
            return;
        };
        let _scale = self.surfaces.desktop_menu.enter();
        // The card is drawn at its own origin; the frame places it.
        let local = crate::context_menu::DesktopContextMenuState {
            x: 0,
            y: 0,
            hover_idx: menu.hover_idx,
            submenu_open: menu.submenu_open,
            submenu_hover_idx: menu.submenu_hover_idx,
        };
        let items = crate::context_menu::desktop_item_list();
        let panels = desktop_menu_panels(items.len(), local.submenu_open);
        let card_buf = self.paint_desktop_menu_card(&frame, &local, &items, &panels);
        let mut menu_px =
            crate::render_scratch::canvas(frame.surface_w, frame.surface_h);
        crate::popup_card::paint_card_panels_with_shadow(
            &mut menu_px,
            frame.surface_w,
            frame.surface_h,
            frame.card_w,
            frame.card_h,
            &card_buf,
            &panels,
            &self.theme,
        );
        self.present_desktop_menu(reason, &frame, &menu_px, &panels);
    }

    /// Sizes and place of the desktop menu, when it is open on a configured
    /// layer of known size.
    fn desktop_menu_frame(&self) -> Option<DesktopMenuFrame> {
        if !self.desktop_menu.open || !self.surfaces.desktop_menu.configured {
            return None;
        }
        self.desktop_menu.context.as_ref()?;
        let (full_w, full_h) = self.desktop_menu.full;
        if full_w == 0 || full_h == 0 {
            return None;
        }
        let surface_w = self.surfaces.desktop_menu.width.max(1);
        let surface_h = self.surfaces.desktop_menu.height.max(1);
        let pad2 = 2 * crate::POPUP_SHADOW_PAD as u32;
        Some(DesktopMenuFrame {
            surface_w,
            surface_h,
            full_w,
            full_h,
            card_w: surface_w.saturating_sub(pad2).max(1),
            card_h: surface_h.saturating_sub(pad2).max(1),
            origin: self.desktop_menu_origin(),
        })
    }

    /// The menu's cards with their items, framed when the theme draws glass.
    fn paint_desktop_menu_card(
        &self,
        frame: &DesktopMenuFrame,
        local: &crate::context_menu::DesktopContextMenuState,
        items: &[(&'static str, crate::context_menu::DesktopContextMenuAction)],
        panels: &[Rect],
    ) -> crate::render_scratch::Bytes {
        let (card_w, card_h) = (frame.card_w, frame.card_h);
        let mut card_buf = crate::render_scratch::canvas(card_w, card_h);
        crate::context_menu::draw_desktop_overlay(
            &mut card_buf,
            card_w,
            card_h,
            local,
            items,
            &self.theme,
        );
        if !(self.theme.decorations.glass && self.theme.decorations.glass_blur) {
            return card_buf;
        }
        let border = self.theme.colors.border;
        let border_alpha = (self.theme.decorations.glass_frame_alpha.clamp(0.0, 1.0) * 255.0) as u8;
        let border = niwoe_config::Color::rgba(border.r, border.g, border.b, border_alpha);
        for panel in panels {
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
        card_buf
    }

    /// Put the drawn menu on its full-screen layer at its origin, with the
    /// blur behind its cards, and commit.
    fn present_desktop_menu(
        &mut self,
        reason: RepaintReason,
        frame: &DesktopMenuFrame,
        menu_px: &[u8],
        panels: &[Rect],
    ) {
        let (full_w, full_h, origin) = (frame.full_w, frame.full_h, frame.origin);
        let Some((buf, canvas)) = self.surfaces.desktop_menu.buffer.canvas(&self.shm, full_w, full_h)
        else {
            warn!("desktop menu buffer unavailable: reason={:?}", reason);
            return;
        };
        canvas.fill(0);
        blit_at(canvas, full_w, full_h, menu_px, frame.surface_w, frame.surface_h, origin);
        self.glass.set(
            &mut self.glass_surfaces.desktop_menu,
            super::glass::popup_shapes(panels, &self.theme).map(|mut shape| {
                shape.x += origin.0;
                shape.y += origin.1;
                shape
            }),
        );
        if let Err(err) = buf.attach_to(self.surfaces.desktop_menu.layer.wl_surface()) {
            warn!("desktop menu buffer attach failed: {}", err);
            return;
        }
        self.surfaces.desktop_menu.show(full_w, full_h);
        self.surfaces.desktop_menu.layer.commit();
    }

    /// Close the desktop menu, if open.
    pub(crate) fn close_desktop_menu(&mut self) {
        if !self.desktop_menu.open && self.desktop_menu.context.is_none() {
            return;
        }
        self.desktop_menu.context = None;
        self.desktop_menu.open = false;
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
        self.surfaces.desktop_menu.width = base_w;
        self.surfaces.desktop_menu.height = base_h;
        self.surfaces.desktop_menu.layer
            .set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
        self.surfaces.desktop_menu.layer.set_size(0, 0);
        crate::wayland::render::unmap_layer_surface(
            &self.surfaces.desktop_menu.layer,
            smithay_client_toolkit::shell::wlr_layer::Layer::Overlay,
        );
        // The null buffer is committed: give the full-screen memory back.
        self.surfaces.desktop_menu.buffer.release();
        crate::render_scratch::release_large();
        // An unmapped layer surface starts over: no buffer until niri has
        // configured it again (see the open path).
        self.surfaces.desktop_menu.configured = false;
    }

    pub(crate) fn draw_wifi_modal(&mut self, _qh: &QueueHandle<Self>, reason: RepaintReason) {
        if !self.wifi_modal.open || !self.surfaces.wifi_modal.configured {
            return;
        }
        let _scale = self.surfaces.wifi_modal.enter();
        let width = crate::wifi_password_modal::MODAL_WIDTH as u32;
        let height = crate::wifi_password_modal::MODAL_HEIGHT as u32;
        let ssid = self
            .wifi_modal
            .prompt
            .as_ref()
            .map(|network| network.ssid.clone())
            .unwrap_or_default();
        let pw_len = self.wifi_modal.input.chars().count();
        for attempt in 0..CANVAS_RETRY_ATTEMPTS {
            let buf = buffer::buffer_for(
                &mut self.pool,
                &mut self.surfaces.wifi_modal.buffer,
                width,
                height,
            );
            let Some(buf) = buf else {
                warn!("wifi modal buffer unavailable: reason={:?}", reason);
                return;
            };
            let Some(canvas) = buf.canvas(&mut self.pool) else {
                self.surfaces.wifi_modal.buffer = None;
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
                self.wifi_modal.hover,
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
            if let Err(err) = buf.attach_to(self.surfaces.wifi_modal.layer.wl_surface()) {
                warn!("wifi modal buffer attach failed: {}", err);
                return;
            }
            self.surfaces.wifi_modal.show(width, height);
            self.surfaces.wifi_modal.layer.commit();
            return;
        }
    }

    pub(crate) fn unmap_wifi_modal(&mut self, _reason: CommitReason) {
        // Keep a valid anchored size on the unmap commit (same protocol-safety
        // reasoning as unmap_consent).
        self.surfaces.wifi_modal.layer.set_size(
            crate::wifi_password_modal::MODAL_WIDTH as u32,
            crate::wifi_password_modal::MODAL_HEIGHT as u32,
        );
        crate::wayland::render::unmap_layer_surface(
            &self.surfaces.wifi_modal.layer,
            smithay_client_toolkit::shell::wlr_layer::Layer::Overlay,
        );
        // An unmapped layer surface starts over: no buffer until niri has
        // configured it again (see the open path).
        self.surfaces.wifi_modal.configured = false;
    }
}

/// Where the desktop menu is drawn: the full-screen layer (`full`), the
/// drawn part with its shadow pad (`surface`), the card inside it, and
/// where the drawn part starts on the layer.
struct DesktopMenuFrame {
    surface_w: u32,
    surface_h: u32,
    full_w: u32,
    full_h: u32,
    card_w: u32,
    card_h: u32,
    origin: (i32, i32),
}

/// The menu card and, when open, the settings flyout beside it, in card
/// coordinates.
fn desktop_menu_panels(item_count: usize, submenu_open: bool) -> Vec<Rect> {
    use crate::context_menu::{menu_height, submenu_height, MENU_WIDTH, SUBMENU_GAP, SUBMENU_WIDTH};
    let mut panels = vec![Rect {
        x: 0,
        y: 0,
        w: MENU_WIDTH,
        h: menu_height(item_count),
    }];
    if submenu_open {
        panels.push(Rect {
            x: MENU_WIDTH + SUBMENU_GAP,
            y: 0,
            w: SUBMENU_WIDTH,
            h: submenu_height(),
        });
    }
    panels
}

/// Copy the canvas `src` (`w`x`h`) into the canvas `dst` (`dst_w`x`dst_h`) at
/// `origin`, clipped to it. All logical, both of the current scale.
fn blit_at(dst: &mut [u8], dst_w: u32, dst_h: u32, src: &[u8], w: u32, h: u32, origin: (i32, i32)) {
    let scale = niwoe_ui::scale::current();
    let (dst_w, dst_h, w, h) = (scale.len(dst_w), scale.len(dst_h), scale.len(w), scale.len(h));
    let (ox, oy) = (scale.px(origin.0), scale.px(origin.1));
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

#[cfg(test)]
mod desktop_menu_tests {
    use super::desktop_menu_panels;
    use crate::context_menu as menu;

    #[test]
    fn the_flyout_sits_beside_the_menu_and_both_fit_the_card() {
        let n = menu::desktop_item_list().len();
        for submenu_open in [false, true] {
            let panels = desktop_menu_panels(n, submenu_open);
            assert_eq!(panels.len(), if submenu_open { 2 } else { 1 });
            assert_eq!((panels[0].x, panels[0].h), (0, menu::menu_height(n)));
            for panel in &panels {
                assert!(panel.x + panel.w <= menu::total_menu_width(submenu_open));
                assert!(panel.y + panel.h <= menu::surface_height(n, submenu_open));
            }
        }
        let flyout = desktop_menu_panels(n, true)[1];
        assert_eq!(flyout.x, menu::MENU_WIDTH + menu::SUBMENU_GAP);
    }
}
