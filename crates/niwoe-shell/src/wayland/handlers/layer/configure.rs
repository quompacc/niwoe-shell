use super::*;

impl NiwoeShell {
    /// The wallpaper layer of a screen: the whole output.
    pub(super) fn configure_desktop(&mut self, index: usize, size: (u32, u32)) {
        let screen = &mut self.screens[index];
        let (width, height) = size;
        tracing::debug!(output = %screen.name, "desktop configure: size={width}x{height}");
        screen.desktop.configured = true;
        screen.desktop.width = width.max(1);
        screen.desktop.height = height.max(1);
        // sctk has acked the configure. With a wallpaper on screen,
        // commit to keep the old picture until the new size is ready.
        // Before the first one there is nothing to unmap: a commit then
        // would only ask niri for another configure, so the ack waits
        // for the wallpaper's own commit.
        if screen.wallpaper_shown {
            smithay_client_toolkit::shell::WaylandSurface::commit(&*screen.desktop.layer);
        }
        self.request_wallpaper();
    }

    /// The desktop menu's layer covers the output while open.
    pub(super) fn configure_desktop_menu(&mut self, qh: &QueueHandle<Self>, size: (u32, u32)) {
        // The menu's layer covers the output while open; the card is
        // drawn at its place inside it.
        self.desktop_menu.full = size;
        self.surfaces.desktop_menu.configured = true;
        if self.desktop_menu.open {
            self.draw_desktop_menu(qh, RepaintReason::LayerConfigure);
        }
    }

    /// The bar of a screen: as wide as its output.
    pub(super) fn configure_panel(
        &mut self,
        qh: &QueueHandle<Self>,
        index: usize,
        size: (u32, u32),
    ) {
        let screen = &mut self.screens[index];
        let (width, height) = size;
        tracing::info!(output = %screen.name, "panel configure: size={width}x{height}");
        screen.panel.configured = true;
        screen.panel.width = width;
        screen.working();
        // niri told the windows before this screen was there.
        self.warm_task_icons();
        self.draw_panel(qh, RepaintReason::LayerConfigure);
    }

    /// The Hub: full-screen or the fixed floating card.
    pub(super) fn configure_launcher(&mut self, qh: &QueueHandle<Self>, size: (u32, u32)) {
        let requested_w = if size.0 > 0 { size.0 } else { LAUNCHER_WIDTH };
        let requested_h = if size.1 > 0 { size.1 } else { LAUNCHER_HEIGHT };
        let clamped_w = requested_w.min(LAUNCHER_WIDTH);
        let clamped_h = requested_h.min(LAUNCHER_HEIGHT);
        // info! (temp) — diagnosing "launcher won't open": confirms the layer
        // configure actually reaches the shell (counterpart to draw skip).
        tracing::info!(
            "launcher configure: requested={}x{} clamped={}x{} open={} fullscreen={}",
            requested_w,
            requested_h,
            clamped_w,
            clamped_h,
            self.launcher.state.open,
            self.launcher.is_fullscreen
        );
        if self.launcher.is_fullscreen {
            // Fullscreen mode: the Hub spans the output; Control Center
            // starts below the persistent panel reservation.
            self.surfaces
                .launcher
                .layer
                .set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
            self.surfaces.launcher.layer.set_margin(0, 0, 0, 0);
            self.surfaces.launcher.layer.set_exclusive_zone(-1);
            self.surfaces.launcher.layer.set_size(0, 0);
            let w = size.0.max(1);
            let h = size.1.max(1);
            self.surfaces.launcher.configured = true;
            self.launcher.pace.reset();
            self.surfaces.launcher.width = w;
            self.surfaces.launcher.height = h;
            let (x, y, _, _) = self.launcher_card_rect();
            self.launcher.visual_x = x;
            self.launcher.visual_y = y;
            tracing::debug!(
                "launcher fullscreen: {}x{} visual@({},{})",
                w,
                h,
                self.launcher.visual_x,
                self.launcher.visual_y
            );
        } else {
            self.surfaces
                .launcher
                .layer
                .set_anchor(Anchor::BOTTOM | Anchor::LEFT);
            self.surfaces
                .launcher
                .layer
                .set_margin(0, 0, crate::SHELL_POPUP_BOTTOM_MARGIN, 8);
            self.surfaces.launcher.layer.set_exclusive_zone(0);
            self.surfaces
                .launcher
                .layer
                .set_size(LAUNCHER_WIDTH, LAUNCHER_HEIGHT);
            self.surfaces.launcher.configured = true;
            self.launcher.pace.reset();
            self.surfaces.launcher.width = LAUNCHER_WIDTH;
            self.surfaces.launcher.height = LAUNCHER_HEIGHT;
        }
        if self.launcher.state.open {
            self.draw_launcher(qh, RepaintReason::LayerConfigure);
        }
    }

    /// The calendar popup below the clock.
    pub(super) fn configure_calendar(&mut self, qh: &QueueHandle<Self>, size: (u32, u32)) {
        let surface_w = crate::popup_surface_w(CALENDAR_POPUP_WIDTH);
        let surface_h = crate::popup_surface_h(CALENDAR_POPUP_HEIGHT);
        tracing::debug!(
            "calendar popup configure: requested={}x{} surface={}x{}",
            size.0,
            size.1,
            surface_w,
            surface_h
        );
        crate::bar_place::popup(&self.surfaces.calendar.layer, crate::bar_place::at_clock());
        self.surfaces.calendar.layer.set_exclusive_zone(0);
        self.surfaces.calendar.layer.set_size(surface_w, surface_h);
        self.surfaces.calendar.configured = true;
        self.surfaces.calendar.width = surface_w;
        self.surfaces.calendar.height = surface_h;
        if self.calendar.open {
            self.draw_calendar_popup(qh, RepaintReason::LayerConfigure);
        }
    }

    /// The workspace popup below its button.
    pub(super) fn configure_workspace_popup(&mut self, qh: &QueueHandle<Self>, size: (u32, u32)) {
        let surface_w = crate::popup_surface_w(WORKSPACE_POPUP_WIDTH);
        let surface_h = crate::popup_surface_h(WORKSPACE_POPUP_HEIGHT);
        tracing::debug!(
            "workspace popup configure: requested={}x{} surface={}x{}",
            size.0,
            size.1,
            surface_w,
            surface_h
        );
        crate::bar_place::popup(
            &self.surfaces.workspace.layer,
            crate::bar_place::Along::Left(self.workspace_popup_left_margin()),
        );
        self.surfaces.workspace.layer.set_exclusive_zone(0);
        self.surfaces.workspace.layer.set_size(surface_w, surface_h);
        self.surfaces.workspace.configured = true;
        self.surfaces.workspace.width = surface_w;
        self.surfaces.workspace.height = surface_h;
        if self.workspace_popup.open {
            self.draw_workspace_popup(qh, RepaintReason::LayerConfigure);
        }
    }

    /// The notification toasts.
    pub(super) fn configure_notification(&mut self, qh: &QueueHandle<Self>, size: (u32, u32)) {
        let surface_w = crate::NOTIFICATION_WIDTH;
        let surface_h = crate::NOTIFICATION_HEIGHT;
        tracing::debug!(
            "notification configure: requested={}x{} surface={}x{}",
            size.0,
            size.1,
            surface_w,
            surface_h
        );
        self.surfaces.notification.configured = true;
        self.surfaces.notification.width = surface_w;
        self.surfaces.notification.height = surface_h;
        // An empty queue leaves the surface unmapped; unmapping again
        // here would re-arm it and loop on configure events.
        if self.notification_surface_wanted() {
            self.draw_notification_popup(qh, RepaintReason::LayerConfigure);
        }
    }

    /// The Wi-Fi password modal.
    pub(super) fn configure_wifi_modal(&mut self, qh: &QueueHandle<Self>) {
        // anchor=None, so the compositor centers it, but it must carry a
        // nonzero size on every commit (else wlr-layer-shell error 1).
        // Re-assert on each configure (sctk drops it after unmap).
        let desired_w = crate::wifi_password_modal::MODAL_WIDTH as u32;
        let desired_h = crate::wifi_password_modal::MODAL_HEIGHT as u32;
        self.surfaces
            .wifi_modal
            .layer
            .set_size(desired_w, desired_h);
        self.surfaces.wifi_modal.configured = true;
        if self.wifi_modal.open {
            self.draw_wifi_modal(qh, RepaintReason::LayerConfigure);
        }
    }

    /// Configure of the shared popup layer: whatever it shows now decides
    /// its geometry and what is drawn.
    pub(super) fn configure_shared_popup(&mut self, qh: &QueueHandle<Self>, size: (u32, u32)) {
        match &self.shared_popup {
            SharedPopup::StatusNotifierMenu(_) => self.configure_tray_menu(qh, size),
            SharedPopup::VolumeOsd | SharedPopup::PowerProfileOsd(_) => self.configure_osd(qh),
            SharedPopup::Hint(_) => {
                self.place_hint();
                self.surfaces.network.configured = true;
                self.draw_hint(RepaintReason::LayerConfigure);
            }
            SharedPopup::Audio => self.configure_audio_popup(qh, size),
            SharedPopup::Network | SharedPopup::None => self.configure_network_popup(qh, size),
        }
    }

    /// A tray item's menu, right of the bar.
    fn configure_tray_menu(&mut self, qh: &QueueHandle<Self>, size: (u32, u32)) {
        tracing::debug!(
            "status-notifier menu configure: requested={}x{} desired={}x{}",
            size.0,
            size.1,
            self.tray.menu_width,
            self.tray.menu_height
        );
        if let Some(menu) = self.shared_popup.status_notifier_menu() {
            crate::bar_place::popup(&self.surfaces.network.layer, menu.along);
        }
        self.surfaces.network.layer.set_exclusive_zone(0);
        // Both already include the shadow pad (open path).
        self.surfaces
            .network
            .layer
            .set_size(self.tray.menu_width, self.tray.menu_height);
        self.surfaces.network.configured = true;
        self.draw_status_notifier_menu(qh, RepaintReason::LayerConfigure);
    }

    /// The volume or power profile OSD above the bottom edge.
    fn configure_osd(&mut self, qh: &QueueHandle<Self>) {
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
        self.surfaces.network.configured = true;
        self.audio.osd_width = crate::popup_surface_w(crate::VOLUME_OSD_WIDTH);
        self.audio.osd_height = crate::popup_surface_h(crate::VOLUME_OSD_HEIGHT);
        self.draw_volume_osd(qh, RepaintReason::LayerConfigure);
    }

    /// The audio popup of the status button.
    fn configure_audio_popup(&mut self, qh: &QueueHandle<Self>, size: (u32, u32)) {
        tracing::debug!(
            "audio popup configure: requested={}x{} desired={}x{}",
            size.0,
            size.1,
            AUDIO_POPUP_WIDTH,
            AUDIO_POPUP_HEIGHT
        );
        crate::bar_place::popup(
            &self.surfaces.network.layer,
            crate::bar_place::Along::Right(AUDIO_POPUP_RIGHT_MARGIN),
        );
        self.surfaces.network.layer.set_exclusive_zone(0);
        self.surfaces.network.layer.set_size(
            crate::popup_surface_w(AUDIO_POPUP_WIDTH),
            crate::popup_surface_h(AUDIO_POPUP_HEIGHT),
        );
        self.surfaces.network.configured = true;
        self.audio.popup_width = crate::popup_surface_w(AUDIO_POPUP_WIDTH);
        self.audio.popup_height = crate::popup_surface_h(AUDIO_POPUP_HEIGHT);
        self.draw_audio_popup(qh, RepaintReason::LayerConfigure);
    }

    /// The side panel, the session menu; also the layer's shape when nothing is shown.
    fn configure_network_popup(&mut self, qh: &QueueHandle<Self>, size: (u32, u32)) {
        tracing::debug!(
            "network popup configure: requested={}x{} desired={}x{}",
            size.0,
            size.1,
            NETWORK_POPUP_WIDTH,
            NETWORK_POPUP_HEIGHT
        );
        if self.side_panel_open() {
            self.surfaces.network.configured = size.0 > 0 && size.1 > 0;
            (self.surfaces.network.width, self.surfaces.network.height) = size;
            self.draw_network_popup(qh, RepaintReason::LayerConfigure);
            return;
        }
        crate::bar_place::popup(
            &self.surfaces.network.layer,
            crate::bar_place::Along::Right(NETWORK_POPUP_RIGHT_MARGIN),
        );
        self.surfaces.network.layer.set_exclusive_zone(0);
        self.surfaces.network.layer.set_size(
            crate::popup_surface_w(NETWORK_POPUP_WIDTH),
            crate::popup_surface_h(NETWORK_POPUP_HEIGHT),
        );
        self.surfaces.network.configured = true;
        self.surfaces.network.width = crate::popup_surface_w(NETWORK_POPUP_WIDTH);
        self.surfaces.network.height = crate::popup_surface_h(NETWORK_POPUP_HEIGHT);
        if self.shared_popup.is_network() {
            self.draw_network_popup(qh, RepaintReason::LayerConfigure);
        }
    }
}
