//! A surface got the scale of its output, or that scale changed.

use niwoe_sys::hidpi::{ScaleHandler, SurfaceScale};
use niwoe_ui::scale::Scale;
use smithay_client_toolkit::shell::WaylandSurface;
use wayland_client::{protocol::wl_surface::WlSurface, QueueHandle};

use crate::wayland::{NiwoeShell, RepaintReason};

impl ScaleHandler for NiwoeShell {
    fn surface_scale_changed(&mut self, qh: &QueueHandle<Self>, surface: &WlSurface) {
        self.load_icons_for_scale(surface);
        self.redraw_surface(qh, surface);
    }
}

impl NiwoeShell {
    /// The whole scale of `wl_surface`, for a compositor without
    /// `wp_fractional_scale_v1`.
    pub(crate) fn surface_whole_scale(
        &mut self,
        qh: &QueueHandle<Self>,
        surface: &WlSurface,
        factor: i32,
    ) {
        if self
            .surface_scale(surface)
            .is_some_and(|scale| scale.set_whole(factor))
        {
            self.surface_scale_changed(qh, surface);
        }
    }

    /// The scale of one of the shell's surfaces.
    pub(crate) fn scale_of(&self, surface: &WlSurface) -> Scale {
        self.surface_scale(surface)
            .map_or(Scale::ONE, crate::wayland::layer_slot::drawing_scale)
    }

    fn surface_scale(&self, surface: &WlSurface) -> Option<&SurfaceScale> {
        self.screens
            .iter()
            .find_map(|s| {
                if s.has_bar(surface) {
                    Some(&s.panel.scale)
                } else {
                    s.has_desktop(surface).then_some(&s.desktop.scale)
                }
            })
            .or_else(|| self.surfaces.scale_of(surface))
            .or_else(|| {
                let page = self.page.window()?;
                (page.window.wl_surface() == surface).then_some(&page.scale)
            })
    }

    /// A scale seen for the first time needs the icons in its size: the
    /// bar's now, the Hub's from its worker.
    pub(crate) fn load_icons_for_scale(&mut self, surface: &WlSurface) {
        let scale = self.scale_of(surface);
        if !crate::output_scale::note(scale) {
            return;
        }
        tracing::info!("output scale {:.0} %", scale.factor() * 100.0);
        crate::wayland::init::assets::warm_common(&mut self.icon_cache, &self.bar.pinned_apps);
        crate::panel_view::warm_status_notifier_icons(&mut self.icon_cache, &self.tray.items);
        self.warm_task_icons();
        self.reload_launcher_icons();
    }

    fn redraw_surface(&mut self, qh: &QueueHandle<Self>, surface: &WlSurface) {
        let reason = RepaintReason::LayerConfigure;
        if let Some(screen) = self.screens.iter_mut().find(|s| s.has_bar(surface)) {
            screen.last_signature = None;
            self.draw_panel(qh, reason);
            return;
        }
        let page = self.page.window();
        if page.is_some_and(|page| page.window.wl_surface() == surface) {
            self.rescale_page(qh);
            return;
        }
        let s = &self.surfaces;
        if self.screens.iter().any(|s| s.has_desktop(surface)) {
            self.request_wallpaper();
        } else if s.launcher.layer.wl_surface() == surface {
            if self.launcher.state.open {
                self.draw_launcher(qh, reason);
            }
        } else if s.calendar.layer.wl_surface() == surface {
            self.draw_calendar_popup(qh, reason);
        } else if s.workspace.layer.wl_surface() == surface {
            self.draw_workspace_popup(qh, reason);
        } else if s.network.layer.wl_surface() == surface {
            // Each draws only when the shared layer shows it.
            self.draw_network_popup(qh, reason);
            self.draw_audio_popup(qh, reason);
            self.draw_volume_osd(qh, reason);
            self.draw_status_notifier_menu(qh, reason);
        } else if s.notification.layer.wl_surface() == surface {
            self.draw_notification_popup(qh, reason);
        } else if s.desktop_menu.layer.wl_surface() == surface {
            self.draw_desktop_menu(qh, reason);
        } else if s.wifi_modal.layer.wl_surface() == surface {
            self.draw_wifi_modal(qh, reason);
        }
    }
}
