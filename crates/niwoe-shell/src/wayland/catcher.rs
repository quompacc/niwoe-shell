//! A click beside an open menu of the bar closes it. The menus are only as
//! large as their card, so while one is open an invisible surface lies under
//! it, above the windows of every monitor, and takes that click. The bar
//! keeps its own strip free of it.

use niwoe_sys::hidpi::SurfaceScale;
use smithay_client_toolkit::shell::{
    wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerSurface},
    WaylandSurface,
};
use smithay_client_toolkit::shm::slot::Buffer;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::QueueHandle;

use super::{CommitReason, NiwoeShell, RepaintReason};

pub(crate) struct Catcher {
    // Goes before the surface it belongs to.
    scale: SurfaceScale,
    layer: LayerSurface,
    buffer: Option<Buffer>,
}

impl NiwoeShell {
    /// Whether a menu of the bar is open that a click beside it closes; not
    /// what only tells something for a moment.
    fn bar_menu_open(&self) -> bool {
        let shared = &self.shared_popup;
        self.calendar.open
            || self.workspace_popup.open
            || shared.is_network()
            || shared.is_weather()
            || shared.is_status_notifier_menu()
    }

    /// After every dispatch: have the surfaces just while a menu is open.
    pub(crate) fn sync_catchers(&mut self) {
        if !self.bar_menu_open() {
            self.catchers.clear();
            return;
        }
        if !self.catchers.is_empty() {
            return;
        }
        for screen in &self.screens {
            let surface = self.glass.compositor().create_surface(&self.qh);
            let scale = self.scales.surface(&surface, &self.qh);
            // One pixel stretched over the monitor; else it would need a
            // picture of the monitor's size.
            if !scale.free_size() {
                return;
            }
            // The menus are on the layer above.
            let layer = self.layer_shell.create_layer_surface(
                &self.qh,
                surface,
                Layer::Top,
                Some("niwoe-catcher"),
                Some(&screen.output),
            );
            layer.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
            layer.set_size(0, 0);
            layer.set_exclusive_zone(0);
            layer.set_keyboard_interactivity(KeyboardInteractivity::None);
            layer.commit();
            self.catchers.push(Catcher {
                scale,
                layer,
                buffer: None,
            });
        }
    }

    /// niri gave `layer` its size; false when it is no catcher.
    pub(crate) fn configure_catcher(&mut self, layer: &LayerSurface, size: (u32, u32)) -> bool {
        let Some(catcher) = self.catchers.iter_mut().find(|c| c.layer == *layer) else {
            return false;
        };
        if catcher.buffer.is_none() {
            let format = crate::buffer::shm_buffer_format();
            match self.pool.create_buffer(1, 1, 4, format) {
                Ok((buffer, pixel)) => {
                    pixel.fill(0);
                    catcher.buffer = Some(buffer);
                }
                Err(error) => {
                    tracing::warn!("no surface to catch clicks: {error}");
                    return true;
                }
            }
        }
        let surface = catcher.layer.wl_surface();
        catcher.scale.apply(size.0, size.1);
        if let Some(buffer) = &catcher.buffer {
            // Never drawn again, so it does not matter whether niri still
            // holds it.
            surface.attach(Some(buffer.wl_buffer()), 0, 0);
        }
        surface.damage_buffer(0, 0, 1, 1);
        surface.commit();
        true
    }

    /// niri closed it with its monitor.
    pub(crate) fn catcher_closed(&mut self, layer: &LayerSurface) -> bool {
        let before = self.catchers.len();
        self.catchers.retain(|c| c.layer != *layer);
        self.catchers.len() != before
    }

    pub(crate) fn is_catcher(&self, surface: &WlSurface) -> bool {
        self.catchers
            .iter()
            .any(|c| c.layer.wl_surface() == surface)
    }

    /// A press beside the open menu: it closes, and nothing else happens.
    pub(crate) fn close_bar_menus(&mut self, qh: &QueueHandle<Self>) {
        self.close_calendar_popup(CommitReason::Input);
        self.close_workspace_popup(CommitReason::Input);
        if !self.shared_popup.is_osd() {
            self.close_shared_popup(CommitReason::Input);
        }
        self.draw_panel(qh, RepaintReason::Pointer);
    }
}
