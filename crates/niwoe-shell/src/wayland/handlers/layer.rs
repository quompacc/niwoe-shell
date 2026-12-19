use smithay_client_toolkit::shell::wlr_layer::{
    Anchor, LayerShellHandler, LayerSurface, LayerSurfaceConfigure,
};
use tracing::{debug, warn};
use wayland_client::{Connection, QueueHandle};

use crate::wayland::shared_popup::SharedPopup;
use crate::wayland::{NiwoeShell, RepaintReason};
use crate::{
    AUDIO_POPUP_HEIGHT, AUDIO_POPUP_RIGHT_MARGIN, AUDIO_POPUP_WIDTH, CALENDAR_POPUP_HEIGHT,
    CALENDAR_POPUP_WIDTH, LAUNCHER_HEIGHT, LAUNCHER_WIDTH, NETWORK_POPUP_HEIGHT,
    NETWORK_POPUP_RIGHT_MARGIN, NETWORK_POPUP_WIDTH, SNI_MENU_RIGHT_MARGIN, WORKSPACE_POPUP_HEIGHT,
    WORKSPACE_POPUP_WIDTH,
};

impl LayerShellHandler for NiwoeShell {
    fn closed(&mut self, _conn: &Connection, qh: &QueueHandle<Self>, layer: &LayerSurface) {
        if self.surfaces.panel.layer == *layer {
            self.surfaces_lost();
            return;
        }

        if self.surfaces.desktop.layer == *layer {
            warn!("Desktop background layer surface closed by compositor; disabling desktop menu input");
            self.surfaces.desktop.configured = false;
            self.desktop_mapped = false;
            self.desktop_context_menu = None;
            self.desktop_menu_open = false;
            return;
        }

        if self.surfaces.desktop_menu.layer == *layer {
            warn!("Desktop menu layer surface closed by compositor; recovering menu state");
            self.surfaces.desktop_menu.configured = false;
            self.desktop_context_menu = None;
            self.desktop_menu_open = false;
            return;
        }

        if self.surfaces.launcher.layer == *layer {
            warn!("Launcher layer surface closed by compositor; recovering launcher state");
            self.panel_preview.clear();
            self.launcher_state.open = false;
            self.surfaces.launcher.configured = false;
            self.launcher_dirty = false;
            self.draw_panel(qh, RepaintReason::LayerConfigure);
            return;
        }

        if self.surfaces.calendar.layer == *layer {
            warn!("Calendar popup layer surface closed by compositor; recovering popup state");
            self.calendar_popup_open = false;
            self.surfaces.calendar.configured = false;
            self.calendar_dirty = false;
            self.draw_panel(qh, RepaintReason::LayerConfigure);
            return;
        }

        if self.surfaces.workspace.layer == *layer {
            warn!("Workspace popup layer surface closed by compositor; recovering popup state");
            self.workspace_popup_open = false;
            self.surfaces.workspace.configured = false;
            self.workspace_dirty = false;
            self.draw_panel(qh, RepaintReason::LayerConfigure);
            return;
        }

        if self.surfaces.network.layer == *layer {
            warn!("Network popup layer surface closed by compositor; recovering popup state");
            self.shared_popup = SharedPopup::None;
            self.volume_osd_hide_at = None;
            self.audio_volume_dragging = false;
            self.surfaces.network.configured = false;
            self.network_dirty = false;
            self.audio_dirty = false;
            self.draw_panel(qh, RepaintReason::LayerConfigure);
            return;
        }

        if self.surfaces.notification.layer == *layer {
            // Only what was on screen goes; the history behind the bell stays.
            warn!("Notification layer surface closed by compositor; hiding toasts");
            self.notification_center.hide_toasts();
            self.notification_history_open = false;
            self.notification_mapped = false;
            self.surfaces.notification.configured = false;
            self.notification_dirty = false;
            self.draw_panel(qh, RepaintReason::LayerConfigure);
            return;
        }

        if self.surfaces.wifi_modal.layer == *layer {
            warn!("Wi-Fi password modal layer surface closed by compositor; clearing modal state");
            self.surfaces.wifi_modal.configured = false;
            self.wifi_modal_open = false;
            self.wifi_password_prompt = None;
            self.wifi_password_input.clear();
            self.wifi_modal_hover = None;
            return;
        }

        warn!("Unknown layer surface closed by compositor");
    }

    fn configure(
        &mut self,
        _conn: &Connection,
        qh: &QueueHandle<Self>,
        layer: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _serial: u32,
    ) {
        if self.surfaces.desktop.layer == *layer {
            let width = if configure.new_size.0 > 0 {
                configure.new_size.0
            } else {
                self.panel_output_width_fallback().unwrap_or(1) as u32
            };
            let height = if configure.new_size.1 > 0 {
                configure.new_size.1
            } else {
                self.output_height_fallback()
                    .unwrap_or(crate::PANEL_HEIGHT as i32 + 1) as u32
            };
            tracing::debug!("desktop configure: size={}x{}", width, height);
            self.surfaces.desktop.configured = true;
            self.surfaces.desktop.width = width.max(1);
            self.surfaces.desktop.height = height.max(1);
            // sctk has acked the configure. With a wallpaper on screen,
            // commit to keep the old picture until the new size is ready.
            // Before the first one there is nothing to unmap: a commit then
            // would only ask niri for another configure, so the ack waits
            // for the wallpaper's own commit.
            if self.desktop_mapped {
                smithay_client_toolkit::shell::WaylandSurface::commit(&self.surfaces.desktop.layer);
            }
            self.request_wallpaper();
        } else if self.surfaces.desktop_menu.layer == *layer {
            // The menu's layer covers the output while open; the card is
            // drawn at its place inside it.
            self.desktop_menu_full = configure.new_size;
            self.surfaces.desktop_menu.configured = true;
            if self.desktop_menu_open {
                self.draw_desktop_menu(qh, RepaintReason::LayerConfigure);
            }
        } else if self.surfaces.panel.layer == *layer {
            tracing::info!(
                "panel configure: size={}x{}",
                configure.new_size.0,
                configure.new_size.1
            );
            self.surfaces.panel.configured = true;
            self.surfaces_working();
            if configure.new_size.0 > 0 {
                self.surfaces.panel.width = configure.new_size.0;
            } else if let Some(output_width) = self.panel_output_width_fallback() {
                self.surfaces.panel.width = output_width as u32;
                debug!(
                    "panel configure width fallback used: output_width={} (configure width was 0)",
                    output_width
                );
            }
            self.draw_panel(qh, RepaintReason::LayerConfigure);
        } else if self.surfaces.launcher.layer == *layer {
            let requested_w = if configure.new_size.0 > 0 {
                configure.new_size.0
            } else {
                LAUNCHER_WIDTH
            };
            let requested_h = if configure.new_size.1 > 0 {
                configure.new_size.1
            } else {
                LAUNCHER_HEIGHT
            };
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
                self.launcher_state.open,
                self.launcher_is_fullscreen
            );
            if self.launcher_is_fullscreen {
                // Fullscreen mode: the Hub spans the output; Control Center
                // starts below the persistent panel reservation.
                self.surfaces
                    .launcher
                    .layer
                    .set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
                self.surfaces.launcher.layer.set_margin(0, 0, 0, 0);
                self.surfaces.launcher.layer.set_exclusive_zone(-1);
                self.surfaces.launcher.layer.set_size(0, 0);
                let w = configure.new_size.0.max(1);
                let h = configure.new_size.1.max(1);
                self.surfaces.launcher.configured = true;
                self.surfaces.launcher.width = w;
                self.surfaces.launcher.height = h;
                let (x, y, _, _) = self.launcher_card_rect();
                self.launcher_visual_x = x;
                self.launcher_visual_y = y;
                tracing::debug!(
                    "launcher fullscreen: {}x{} visual@({},{})",
                    w,
                    h,
                    self.launcher_visual_x,
                    self.launcher_visual_y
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
                self.surfaces.launcher.width = LAUNCHER_WIDTH;
                self.surfaces.launcher.height = LAUNCHER_HEIGHT;
            }
            if self.launcher_state.open {
                self.draw_launcher(qh, RepaintReason::LayerConfigure);
            }
        } else if self.surfaces.calendar.layer == *layer {
            let surface_w = crate::popup_surface_w(CALENDAR_POPUP_WIDTH);
            let surface_h = crate::popup_surface_h(CALENDAR_POPUP_HEIGHT);
            tracing::debug!(
                "calendar popup configure: requested={}x{} surface={}x{}",
                configure.new_size.0,
                configure.new_size.1,
                surface_w,
                surface_h
            );
            self.surfaces.calendar.layer.set_anchor(Anchor::TOP);
            self.surfaces
                .calendar
                .layer
                .set_margin(crate::PANEL_POPUP_TOP_MARGIN, 0, 0, 0);
            self.surfaces.calendar.layer.set_exclusive_zone(0);
            self.surfaces.calendar.layer.set_size(surface_w, surface_h);
            self.surfaces.calendar.configured = true;
            self.surfaces.calendar.width = surface_w;
            self.surfaces.calendar.height = surface_h;
            if self.calendar_popup_open {
                self.draw_calendar_popup(qh, RepaintReason::LayerConfigure);
            }
        } else if self.surfaces.workspace.layer == *layer {
            let surface_w = crate::popup_surface_w(WORKSPACE_POPUP_WIDTH);
            let surface_h = crate::popup_surface_h(WORKSPACE_POPUP_HEIGHT);
            tracing::debug!(
                "workspace popup configure: requested={}x{} surface={}x{}",
                configure.new_size.0,
                configure.new_size.1,
                surface_w,
                surface_h
            );
            self.surfaces
                .workspace
                .layer
                .set_anchor(Anchor::TOP | Anchor::LEFT);
            self.surfaces.workspace.layer.set_margin(
                crate::PANEL_POPUP_TOP_MARGIN,
                0,
                0,
                self.workspace_popup_left_margin(),
            );
            self.surfaces.workspace.layer.set_exclusive_zone(0);
            self.surfaces.workspace.layer.set_size(surface_w, surface_h);
            self.surfaces.workspace.configured = true;
            self.surfaces.workspace.width = surface_w;
            self.surfaces.workspace.height = surface_h;
            if self.workspace_popup_open {
                self.draw_workspace_popup(qh, RepaintReason::LayerConfigure);
            }
        } else if self.surfaces.network.layer == *layer {
            self.configure_shared_popup(qh, configure);
        } else if self.surfaces.notification.layer == *layer {
            let surface_w = crate::NOTIFICATION_WIDTH;
            let surface_h = crate::NOTIFICATION_HEIGHT;
            tracing::debug!(
                "notification configure: requested={}x{} surface={}x{}",
                configure.new_size.0,
                configure.new_size.1,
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
        } else if self.surfaces.wifi_modal.layer == *layer {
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
            if self.wifi_modal_open {
                self.draw_wifi_modal(qh, RepaintReason::LayerConfigure);
            }
        }
    }
}

impl NiwoeShell {
    /// Configure of the shared popup layer: whatever it shows now decides
    /// its geometry and what is drawn.
    fn configure_shared_popup(&mut self, qh: &QueueHandle<Self>, configure: LayerSurfaceConfigure) {
        match &self.shared_popup {
            SharedPopup::StatusNotifierMenu(_) => {
                tracing::debug!(
                    "status-notifier menu configure: requested={}x{} desired={}x{}",
                    configure.new_size.0,
                    configure.new_size.1,
                    self.status_notifier_menu_width,
                    self.status_notifier_menu_height
                );
                self.surfaces
                    .network
                    .layer
                    .set_anchor(Anchor::TOP | Anchor::RIGHT);
                self.surfaces.network.layer.set_margin(
                    crate::PANEL_POPUP_TOP_MARGIN,
                    SNI_MENU_RIGHT_MARGIN,
                    0,
                    0,
                );
                self.surfaces.network.layer.set_exclusive_zone(0);
                // Both already include the shadow pad (open path).
                self.surfaces.network.layer.set_size(
                    self.status_notifier_menu_width,
                    self.status_notifier_menu_height,
                );
                self.surfaces.network.configured = true;
                self.draw_status_notifier_menu(qh, RepaintReason::LayerConfigure);
            }
            SharedPopup::VolumeOsd | SharedPopup::PowerProfileOsd(_) => {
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
                self.volume_osd_width = crate::popup_surface_w(crate::VOLUME_OSD_WIDTH);
                self.volume_osd_height = crate::popup_surface_h(crate::VOLUME_OSD_HEIGHT);
                self.draw_volume_osd(qh, RepaintReason::LayerConfigure);
            }
            SharedPopup::Audio => {
                tracing::debug!(
                    "audio popup configure: requested={}x{} desired={}x{}",
                    configure.new_size.0,
                    configure.new_size.1,
                    AUDIO_POPUP_WIDTH,
                    AUDIO_POPUP_HEIGHT
                );
                self.surfaces
                    .network
                    .layer
                    .set_anchor(Anchor::TOP | Anchor::RIGHT);
                self.surfaces.network.layer.set_margin(
                    crate::PANEL_POPUP_TOP_MARGIN,
                    AUDIO_POPUP_RIGHT_MARGIN,
                    0,
                    0,
                );
                self.surfaces.network.layer.set_exclusive_zone(0);
                self.surfaces.network.layer.set_size(
                    crate::popup_surface_w(AUDIO_POPUP_WIDTH),
                    crate::popup_surface_h(AUDIO_POPUP_HEIGHT),
                );
                self.surfaces.network.configured = true;
                self.audio_width = crate::popup_surface_w(AUDIO_POPUP_WIDTH);
                self.audio_height = crate::popup_surface_h(AUDIO_POPUP_HEIGHT);
                self.draw_audio_popup(qh, RepaintReason::LayerConfigure);
            }
            SharedPopup::Network | SharedPopup::None => {
                tracing::debug!(
                    "network popup configure: requested={}x{} desired={}x{}",
                    configure.new_size.0,
                    configure.new_size.1,
                    NETWORK_POPUP_WIDTH,
                    NETWORK_POPUP_HEIGHT
                );
                self.surfaces
                    .network
                    .layer
                    .set_anchor(Anchor::TOP | Anchor::RIGHT);
                self.surfaces.network.layer.set_margin(
                    crate::PANEL_POPUP_TOP_MARGIN,
                    NETWORK_POPUP_RIGHT_MARGIN,
                    0,
                    0,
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
    }

    fn panel_output_width_fallback(&self) -> Option<i32> {
        self.output_state
            .outputs()
            .filter_map(|output| self.output_state.info(&output))
            .filter_map(|info| {
                info.logical_size
                    .map(|(w, _)| w)
                    .or_else(|| {
                        info.modes
                            .iter()
                            .find(|mode| mode.current)
                            .map(|mode| mode.dimensions.0)
                    })
                    .filter(|width| *width > 0)
            })
            .max()
    }

    fn output_height_fallback(&self) -> Option<i32> {
        self.output_state
            .outputs()
            .filter_map(|output| self.output_state.info(&output))
            .filter_map(|info| {
                info.logical_size
                    .map(|(_, h)| h)
                    .or_else(|| {
                        info.modes
                            .iter()
                            .find(|mode| mode.current)
                            .map(|mode| mode.dimensions.1)
                    })
                    .filter(|height| *height > 0)
            })
            .max()
    }
}
