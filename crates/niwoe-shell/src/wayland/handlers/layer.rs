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

mod configure;

impl LayerShellHandler for NiwoeShell {
    fn closed(&mut self, _conn: &Connection, qh: &QueueHandle<Self>, layer: &LayerSurface) {
        if self.surfaces.panel.layer == *layer {
            self.surfaces.mark_lost();
            return;
        }

        if self.surfaces.desktop.layer == *layer {
            warn!("Desktop background layer surface closed by compositor; disabling desktop menu input");
            self.surfaces.desktop.configured = false;
            self.desktop.mapped = false;
            self.desktop_menu.context = None;
            self.desktop_menu.open = false;
            return;
        }

        if self.surfaces.desktop_menu.layer == *layer {
            warn!("Desktop menu layer surface closed by compositor; recovering menu state");
            self.surfaces.desktop_menu.configured = false;
            self.desktop_menu.context = None;
            self.desktop_menu.open = false;
            return;
        }

        if self.surfaces.launcher.layer == *layer {
            warn!("Launcher layer surface closed by compositor; recovering launcher state");
            self.panel_preview.clear();
            self.launcher.state.open = false;
            self.surfaces.launcher.configured = false;
            self.launcher.dirty = false;
            self.draw_panel(qh, RepaintReason::LayerConfigure);
            return;
        }

        if self.surfaces.calendar.layer == *layer {
            warn!("Calendar popup layer surface closed by compositor; recovering popup state");
            self.calendar.open = false;
            self.surfaces.calendar.configured = false;
            self.calendar.dirty = false;
            self.draw_panel(qh, RepaintReason::LayerConfigure);
            return;
        }

        if self.surfaces.workspace.layer == *layer {
            warn!("Workspace popup layer surface closed by compositor; recovering popup state");
            self.workspace_popup.open = false;
            self.surfaces.workspace.configured = false;
            self.workspace_popup.dirty = false;
            self.draw_panel(qh, RepaintReason::LayerConfigure);
            return;
        }

        if self.surfaces.network.layer == *layer {
            warn!("Network popup layer surface closed by compositor; recovering popup state");
            self.shared_popup = SharedPopup::None;
            self.audio.osd_hide_at = None;
            self.audio.volume_dragging = false;
            self.surfaces.network.configured = false;
            self.network.dirty = false;
            self.audio.dirty = false;
            self.draw_panel(qh, RepaintReason::LayerConfigure);
            return;
        }

        if self.surfaces.notification.layer == *layer {
            // Only what was on screen goes; the history behind the bell stays.
            warn!("Notification layer surface closed by compositor; hiding toasts");
            self.notifications.center.hide_toasts();
            self.notifications.history_open = false;
            self.notifications.mapped = false;
            self.surfaces.notification.configured = false;
            self.notifications.dirty = false;
            self.draw_panel(qh, RepaintReason::LayerConfigure);
            return;
        }

        if self.surfaces.wifi_modal.layer == *layer {
            warn!("Wi-Fi password modal layer surface closed by compositor; clearing modal state");
            self.surfaces.wifi_modal.configured = false;
            self.wifi_modal.open = false;
            self.wifi_modal.prompt = None;
            self.wifi_modal.input.clear();
            self.wifi_modal.hover = None;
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
            self.configure_desktop(configure);
        } else if self.surfaces.desktop_menu.layer == *layer {
            self.configure_desktop_menu(qh, configure);
        } else if self.surfaces.panel.layer == *layer {
            self.configure_panel(qh, configure);
        } else if self.surfaces.launcher.layer == *layer {
            self.configure_launcher(qh, configure);
        } else if self.surfaces.calendar.layer == *layer {
            self.configure_calendar(qh, configure);
        } else if self.surfaces.workspace.layer == *layer {
            self.configure_workspace_popup(qh, configure);
        } else if self.surfaces.network.layer == *layer {
            self.configure_shared_popup(qh, configure);
        } else if self.surfaces.notification.layer == *layer {
            self.configure_notification(qh, configure);
        } else if self.surfaces.wifi_modal.layer == *layer {
            self.configure_wifi_modal(qh);
        }
    }
}

impl NiwoeShell {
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
