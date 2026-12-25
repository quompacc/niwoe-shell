//! The shell's layer surfaces with what each one carries: the layer, whether
//! niri configured it, its buffer and its size. A new surface for a slot
//! (`LayerSlot::adopt`) starts over, so none can keep a stale flag or buffer.

use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shm::slot::Buffer;

use niwoe_sys::hidpi::SurfaceScale;
use niwoe_ui::scale::{self, Scale};

use wayland_client::protocol::{wl_output::WlOutput, wl_surface::WlSurface};

use super::layers::{Popup, ScaledLayer};
use super::zoomed_layer::ZoomedLayer;
use crate::surface_memory::{Reuse, SurfaceMemory};
use crate::ui_zoom;

/// What a surface draws into: a buffer from the shared pool, or memory of
/// its own (`surface_memory.rs`).
pub(crate) trait SlotBuffer {
    /// Gives the buffer back; the next draw makes a new one.
    fn release(&mut self);
}

impl SlotBuffer for Option<Buffer> {
    fn release(&mut self) {
        *self = None;
    }
}

impl SlotBuffer for SurfaceMemory {
    fn release(&mut self) {
        SurfaceMemory::release(self);
    }
}

/// The scale to draw at on a surface with `scale`.
pub(crate) fn drawing_scale(scale: &SurfaceScale) -> Scale {
    ui_zoom::current().drawing(Scale::from_steps(scale.steps()))
}

/// Whether a surface counts as configured once it was emptied.
fn after_emptying(configured: bool, drawn: bool) -> bool {
    configured && !drawn
}

/// One layer surface and its state.
pub(crate) struct LayerSlot<B> {
    /// The scale of its output; gone before the surface it belongs to.
    pub(crate) scale: SurfaceScale,
    pub(crate) layer: ZoomedLayer,
    /// The monitor it was put on; `None` when niri picked one.
    pub(crate) output: Option<WlOutput>,
    /// niri has not closed it; a closed one is replaced before it opens.
    pub(crate) alive: bool,
    /// niri sent the first configure for this layer.
    pub(crate) configured: bool,
    /// Something was drawn on it since it last opened. Only then does
    /// closing it start over, with a new first configure to wait for.
    pub(crate) drawn: bool,
    pub(crate) buffer: B,
    /// The size last configured or chosen for drawing.
    pub(crate) width: u32,
    pub(crate) height: u32,
}

impl<B: SlotBuffer> LayerSlot<B> {
    pub(crate) fn new(layer: ScaledLayer, buffer: B, (width, height): (u32, u32)) -> Self {
        Self {
            scale: layer.scale,
            layer: layer.layer,
            output: None,
            alive: true,
            configured: false,
            drawn: false,
            buffer,
            width,
            height,
        }
    }

    /// Draw at this surface's scale while the guard lives.
    pub(crate) fn enter(&self) -> scale::Entered {
        scale::enter(self.drawing_scale())
    }

    /// The monitor's scale, enlarged by the user's text size.
    pub(crate) fn drawing_scale(&self) -> Scale {
        drawing_scale(&self.scale)
    }

    /// Damage the attached buffer whole and show it at `width`×`height`
    /// logical pixels, from the next commit on. Needs the surface's scale
    /// entered.
    pub(crate) fn show(&self, width: u32, height: u32) {
        debug_assert_eq!(scale::current(), self.drawing_scale());
        let output = Scale::from_steps(self.scale.steps());
        let shown = ui_zoom::current().shown(output, width, height);
        self.scale.apply_part(shown.size, shown.part);
        self.layer.wl_surface().damage_buffer(
            0,
            0,
            scale::len(width) as i32,
            scale::len(height) as i32,
        );
    }

    pub(crate) fn on(mut self, output: &WlOutput) -> Self {
        self.output = Some(output.clone());
        self
    }

    /// Takes a new surface in place of the old one. The size stays until
    /// the next configure.
    fn adopt(&mut self, layer: ScaledLayer, output: Option<WlOutput>) {
        self.scale = layer.scale;
        self.layer = layer.layer;
        self.output = output;
        self.alive = true;
        self.configured = false;
        self.drawn = false;
        self.buffer.release();
    }

    /// An empty surface was committed to close it. One closed before it
    /// was drawn keeps its configure: niri sends no second one, and waiting
    /// for it would keep the Hub away for good.
    pub(crate) fn emptied(&mut self) {
        self.configured = after_emptying(self.configured, std::mem::take(&mut self.drawn));
        self.buffer.release();
    }

    /// niri closed the surface: its output is gone.
    pub(crate) fn closed(&mut self) {
        self.alive = false;
        self.configured = false;
        self.drawn = false;
        self.output = None;
    }
}

/// The layer surfaces that exist once; bars and wallpapers are per monitor
/// (`screens.rs`).
pub(crate) struct Surfaces {
    /// The desktop menu. The size is the card with its shadow pad.
    pub(crate) desktop_menu: LayerSlot<SurfaceMemory>,
    /// The Wi-Fi password modal; its size is fixed and not tracked here.
    pub(crate) wifi_modal: LayerSlot<Option<Buffer>>,
    /// The Hub and the Control Center.
    pub(crate) launcher: LayerSlot<SurfaceMemory>,
    pub(crate) calendar: LayerSlot<Option<Buffer>>,
    pub(crate) workspace: LayerSlot<Option<Buffer>>,
    /// The shared popup layer (`shared_popup.rs`); the size is the network
    /// popup's.
    pub(crate) network: LayerSlot<Option<Buffer>>,
    pub(crate) notification: LayerSlot<Option<Buffer>>,
}

/// The size each surface starts with, before its first configure.
pub(crate) struct InitialSizes {
    pub(crate) desktop_menu: (u32, u32),
    pub(crate) launcher: (u32, u32),
    pub(crate) calendar: (u32, u32),
    pub(crate) workspace: (u32, u32),
    pub(crate) network: (u32, u32),
    pub(crate) notification: (u32, u32),
}

impl Surfaces {
    /// Surfaces before any monitor is known. None is committed: each is
    /// replaced by one on its monitor when it first opens.
    pub(crate) fn new(create: impl Fn(Popup) -> ScaledLayer, sizes: InitialSizes) -> Self {
        let large = || SurfaceMemory::new(Reuse::DoubleBuffer);
        let mut new = Self {
            desktop_menu: LayerSlot::new(create(Popup::DesktopMenu), large(), sizes.desktop_menu),
            wifi_modal: LayerSlot::new(create(Popup::WifiModal), None, (0, 0)),
            launcher: LayerSlot::new(create(Popup::Launcher), large(), sizes.launcher),
            calendar: LayerSlot::new(create(Popup::Calendar), None, sizes.calendar),
            workspace: LayerSlot::new(create(Popup::Workspace), None, sizes.workspace),
            network: LayerSlot::new(create(Popup::Shared), None, sizes.network),
            notification: LayerSlot::new(create(Popup::Notification), None, sizes.notification),
        };
        new.launcher.alive = false;
        new.calendar.alive = false;
        new.workspace.alive = false;
        new.network.alive = false;
        new.notification.alive = false;
        new.desktop_menu.alive = false;
        new.wifi_modal.alive = false;
        new
    }

    /// Whether `popup`'s surface is usable, and its monitor.
    pub(crate) fn place_of(&self, popup: Popup) -> (bool, &Option<WlOutput>) {
        match popup {
            Popup::Launcher => (self.launcher.alive, &self.launcher.output),
            Popup::Calendar => (self.calendar.alive, &self.calendar.output),
            Popup::Workspace => (self.workspace.alive, &self.workspace.output),
            Popup::Shared => (self.network.alive, &self.network.output),
            Popup::Notification => (self.notification.alive, &self.notification.output),
            Popup::DesktopMenu => (self.desktop_menu.alive, &self.desktop_menu.output),
            Popup::WifiModal => (self.wifi_modal.alive, &self.wifi_modal.output),
        }
    }

    pub(crate) fn adopt(&mut self, popup: Popup, layer: ScaledLayer, output: Option<WlOutput>) {
        match popup {
            Popup::Launcher => self.launcher.adopt(layer, output),
            Popup::Calendar => self.calendar.adopt(layer, output),
            Popup::Workspace => self.workspace.adopt(layer, output),
            Popup::Shared => self.network.adopt(layer, output),
            Popup::Notification => self.notification.adopt(layer, output),
            Popup::DesktopMenu => self.desktop_menu.adopt(layer, output),
            Popup::WifiModal => self.wifi_modal.adopt(layer, output),
        }
    }

    /// Every slot's surface, scale and monitor.
    fn all(&self) -> [(&ZoomedLayer, &SurfaceScale, &Option<WlOutput>); 7] {
        [
            (
                &self.launcher.layer,
                &self.launcher.scale,
                &self.launcher.output,
            ),
            (
                &self.calendar.layer,
                &self.calendar.scale,
                &self.calendar.output,
            ),
            (
                &self.workspace.layer,
                &self.workspace.scale,
                &self.workspace.output,
            ),
            (
                &self.network.layer,
                &self.network.scale,
                &self.network.output,
            ),
            (
                &self.notification.layer,
                &self.notification.scale,
                &self.notification.output,
            ),
            (
                &self.desktop_menu.layer,
                &self.desktop_menu.scale,
                &self.desktop_menu.output,
            ),
            (
                &self.wifi_modal.layer,
                &self.wifi_modal.scale,
                &self.wifi_modal.output,
            ),
        ]
    }

    pub(crate) fn layers(&self) -> impl Iterator<Item = &ZoomedLayer> {
        self.all().into_iter().map(|(layer, ..)| layer)
    }

    pub(crate) fn scale_of(&self, surface: &WlSurface) -> Option<&SurfaceScale> {
        let mut all = self.all().into_iter();
        all.find(|(layer, ..)| layer.wl_surface() == surface)
            .map(|(_, scale, _)| scale)
    }

    pub(crate) fn output_of(&self, surface: &WlSurface) -> Option<WlOutput> {
        let mut all = self.all().into_iter();
        all.find(|(layer, ..)| layer.wl_surface() == surface)
            .and_then(|(.., output)| output.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::after_emptying;

    #[test]
    fn only_a_drawn_surface_waits_for_a_new_configure() {
        assert!(!after_emptying(true, true));
        // Opened and closed before the first draw: no second configure.
        assert!(after_emptying(true, false));
        assert!(!after_emptying(false, false));
    }
}
