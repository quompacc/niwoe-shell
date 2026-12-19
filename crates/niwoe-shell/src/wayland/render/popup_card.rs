/// A layer surface that shows one popup card with its shadow.
#[derive(Clone, Copy, Debug)]
enum CardSurface {
    Calendar,
    Workspace,
    /// The shared popup layer (`network_layer`).
    Shared,
}

impl NiwoeShell {
    /// Present a drawn popup card: round its corners, paint it with its
    /// shadow into the surface's buffer (a new buffer when the compositor
    /// still holds the old one), set its glass, attach, damage and commit.
    /// `what` names the popup in warnings. False when no buffer could be had.
    fn present_popup_card(
        &mut self,
        target: CardSurface,
        what: &str,
        reason: RepaintReason,
        card: &mut [u8],
        (card_w, card_h): (u32, u32),
        (surface_w, surface_h): (u32, u32),
    ) -> bool {
        round_buffer_corners(
            card,
            card_w as usize,
            card_h as usize,
            crate::ui::tokens::surface_radius_from_config(
                &self.theme,
                niwoe_config::ThemeSurface::Popup,
            ),
        );
        let (slot, glass_surface, layer) = match target {
            CardSurface::Calendar => (
                &mut self.surfaces.calendar.buffer,
                &mut self.glass_surfaces.calendar,
                &self.surfaces.calendar.layer,
            ),
            CardSurface::Workspace => (
                &mut self.surfaces.workspace.buffer,
                &mut self.glass_surfaces.workspace,
                &self.surfaces.workspace.layer,
            ),
            CardSurface::Shared => (
                &mut self.surfaces.network.buffer,
                &mut self.glass_surfaces.network,
                &self.surfaces.network.layer,
            ),
        };
        let stride = buffer::shm_buffer_stride(surface_w);
        for attempt in 0..CANVAS_RETRY_ATTEMPTS {
            let Some(buf) = buffer::buffer_for(&mut self.pool, slot, surface_w, surface_h, stride)
            else {
                warn!("{what} buffer unavailable: reason={:?}", reason);
                return false;
            };
            let Some(canvas) = buf.canvas(&mut self.pool) else {
                *slot = None;
                if attempt + 1 < CANVAS_RETRY_ATTEMPTS {
                    continue;
                }
                warn!("{what} canvas unavailable after retry");
                return false;
            };
            crate::popup_card::paint_card_with_shadow(
                canvas,
                surface_w,
                surface_h,
                card_w,
                card_h,
                card,
                &self.theme,
            );
            self.glass.set(
                glass_surface,
                super::glass::popup_card_shape(card_w, card_h, &self.theme),
            );
            if let Err(err) = buf.attach_to(layer.wl_surface()) {
                warn!("{what} buffer attach failed: {}", err);
                return false;
            }
            layer
                .wl_surface()
                .damage_buffer(0, 0, surface_w as i32, surface_h as i32);
            layer.commit();
            return true;
        }
        false
    }
}
