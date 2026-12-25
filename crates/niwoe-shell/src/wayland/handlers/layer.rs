use smithay_client_toolkit::shell::wlr_layer::{
    Anchor, LayerShellHandler, LayerSurface, LayerSurfaceConfigure,
};
use tracing::warn;
use wayland_client::{Connection, QueueHandle};

use crate::wayland::shared_popup::SharedPopup;
use crate::wayland::{NiwoeShell, RepaintReason};
use crate::{
    AUDIO_POPUP_HEIGHT, AUDIO_POPUP_RIGHT_MARGIN, AUDIO_POPUP_WIDTH, CALENDAR_POPUP_HEIGHT,
    CALENDAR_POPUP_WIDTH, LAUNCHER_HEIGHT, LAUNCHER_WIDTH, NETWORK_POPUP_HEIGHT,
    NETWORK_POPUP_RIGHT_MARGIN, NETWORK_POPUP_WIDTH, WORKSPACE_POPUP_HEIGHT, WORKSPACE_POPUP_WIDTH,
};

mod configure;

impl LayerShellHandler for NiwoeShell {
    fn closed(&mut self, _conn: &Connection, qh: &QueueHandle<Self>, layer: &LayerSurface) {
        for screen in &mut self.screens {
            // The output is going, or the shell builds the screen again
            // after this dispatch.
            if screen.panel.layer == *layer {
                screen.panel.closed();
                return;
            }
            if screen.desktop.layer == *layer {
                screen.desktop.closed();
                screen.wallpaper_shown = false;
                return;
            }
        }

        if self.catcher_closed(layer) {
            return;
        }

        if self.surfaces.desktop_menu.layer == *layer {
            warn!("Desktop menu layer surface closed by compositor; recovering menu state");
            self.surfaces.desktop_menu.closed();
            self.desktop_menu.context = None;
            self.desktop_menu.open = false;
            return;
        }

        if self.surfaces.launcher.layer == *layer {
            warn!("Launcher layer surface closed by compositor; recovering launcher state");
            self.launcher.state.open = false;
            self.surfaces.launcher.closed();
            self.launcher.dirty = false;
            self.draw_panel(qh, RepaintReason::LayerConfigure);
            return;
        }

        if self.surfaces.calendar.layer == *layer {
            warn!("Calendar popup layer surface closed by compositor; recovering popup state");
            self.calendar.open = false;
            self.surfaces.calendar.closed();
            self.calendar.dirty = false;
            self.draw_panel(qh, RepaintReason::LayerConfigure);
            return;
        }

        if self.surfaces.workspace.layer == *layer {
            warn!("Workspace popup layer surface closed by compositor; recovering popup state");
            self.workspace_popup.open = false;
            self.surfaces.workspace.closed();
            self.workspace_popup.dirty = false;
            self.draw_panel(qh, RepaintReason::LayerConfigure);
            return;
        }

        if self.surfaces.network.layer == *layer {
            warn!("Network popup layer surface closed by compositor; recovering popup state");
            self.shared_popup = SharedPopup::None;
            self.audio.osd_hide_at = None;
            self.audio.volume_dragging = false;
            self.surfaces.network.closed();
            self.network.dirty = false;
            self.audio.dirty = false;
            self.draw_panel(qh, RepaintReason::LayerConfigure);
            return;
        }

        if self.surfaces.notification.layer == *layer {
            // Only what was on screen goes; the side panel still lists them.
            warn!("Notification layer surface closed by compositor; hiding toasts");
            self.notifications.center.hide_toasts();
            self.notifications.mapped = false;
            self.surfaces.notification.closed();
            self.notifications.dirty = false;
            self.draw_panel(qh, RepaintReason::LayerConfigure);
            return;
        }

        if self.surfaces.wifi_modal.layer == *layer {
            warn!("Wi-Fi password modal layer surface closed by compositor; clearing modal state");
            self.surfaces.wifi_modal.closed();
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
        self.configure_layer(qh, layer, configure.new_size);
    }
}

impl NiwoeShell {
    /// niri gave `layer` the size `output_size`, in its own pixels.
    pub(crate) fn configure_layer(
        &mut self,
        qh: &QueueHandle<Self>,
        layer: &LayerSurface,
        output_size: (u32, u32),
    ) {
        if self.configure_catcher(layer, output_size) {
            return;
        }
        if let Some(known) = self.zoomed_layers().find(|known| **known == *layer) {
            known.note_configured(output_size);
        }
        let zoom = crate::ui_zoom::current();
        let size = (zoom.inward(output_size.0), zoom.inward(output_size.1));
        if let Some(index) = self.screens.iter().position(|s| s.desktop.layer == *layer) {
            self.configure_desktop(index, size);
        } else if let Some(index) = self.screens.iter().position(|s| s.panel.layer == *layer) {
            self.configure_panel(qh, index, size);
        } else if self.surfaces.desktop_menu.layer == *layer {
            self.configure_desktop_menu(qh, size);
        } else if self.surfaces.launcher.layer == *layer {
            self.configure_launcher(qh, size);
        } else if self.surfaces.calendar.layer == *layer {
            self.configure_calendar(qh, size);
        } else if self.surfaces.workspace.layer == *layer {
            self.configure_workspace_popup(qh, size);
        } else if self.surfaces.network.layer == *layer {
            self.configure_shared_popup(qh, size);
        } else if self.surfaces.notification.layer == *layer {
            self.configure_notification(qh, size);
        } else if self.surfaces.wifi_modal.layer == *layer {
            self.configure_wifi_modal(qh);
        }
    }
}
