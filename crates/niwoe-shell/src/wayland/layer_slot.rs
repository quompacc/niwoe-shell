//! The shell's layer surfaces with what each one carries: the layer, whether
//! niri configured it, its buffer and its size. A fresh set after niri closed
//! the old one starts from `Surfaces::reset`, so no surface can keep a stale
//! flag or buffer.

use smithay_client_toolkit::shell::wlr_layer::LayerSurface;
use smithay_client_toolkit::shm::slot::Buffer;

use super::surfaces::Layers;
use crate::surface_memory::{Reuse, SurfaceMemory};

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

/// One layer surface and its state.
pub(crate) struct LayerSlot<B> {
    pub(crate) layer: LayerSurface,
    /// niri sent the first configure for this layer.
    pub(crate) configured: bool,
    pub(crate) buffer: B,
    /// The size last configured or chosen for drawing.
    pub(crate) width: u32,
    pub(crate) height: u32,
}

impl<B: SlotBuffer> LayerSlot<B> {
    fn new(layer: LayerSurface, buffer: B, (width, height): (u32, u32)) -> Self {
        Self {
            layer,
            configured: false,
            buffer,
            width,
            height,
        }
    }
}

/// Every layer surface of the shell, and whether niri closed them.
pub(crate) struct Surfaces {
    /// The wallpaper. The size is the whole output.
    pub(crate) desktop: LayerSlot<SurfaceMemory>,
    /// The desktop menu. The size is the card with its shadow pad.
    pub(crate) desktop_menu: LayerSlot<SurfaceMemory>,
    /// The Wi-Fi password modal; its size is fixed and not tracked here.
    pub(crate) wifi_modal: LayerSlot<Option<Buffer>>,
    /// The bar; only its width is tracked.
    pub(crate) panel: LayerSlot<Option<Buffer>>,
    /// The Hub and the Control Center.
    pub(crate) launcher: LayerSlot<SurfaceMemory>,
    pub(crate) calendar: LayerSlot<Option<Buffer>>,
    pub(crate) workspace: LayerSlot<Option<Buffer>>,
    /// The shared popup layer (`shared_popup.rs`); the size is the network
    /// popup's.
    pub(crate) network: LayerSlot<Option<Buffer>>,
    pub(crate) notification: LayerSlot<Option<Buffer>>,
    /// niri closed the surfaces; rebuild after this dispatch (`surfaces.rs`).
    pub(crate) lost: bool,
    pub(crate) rebuild_attempts: u8,
}

/// The size each surface starts with, before its first configure.
pub(crate) struct InitialSizes {
    pub(crate) desktop: (u32, u32),
    pub(crate) desktop_menu: (u32, u32),
    pub(crate) panel: (u32, u32),
    pub(crate) launcher: (u32, u32),
    pub(crate) calendar: (u32, u32),
    pub(crate) workspace: (u32, u32),
    pub(crate) network: (u32, u32),
    pub(crate) notification: (u32, u32),
}

impl Surfaces {
    pub(crate) fn new(layers: Layers, sizes: InitialSizes) -> Self {
        Self {
            desktop: LayerSlot::new(
                layers.desktop,
                SurfaceMemory::new(Reuse::FreshPool),
                sizes.desktop,
            ),
            desktop_menu: LayerSlot::new(
                layers.desktop_menu,
                SurfaceMemory::new(Reuse::DoubleBuffer),
                sizes.desktop_menu,
            ),
            wifi_modal: LayerSlot::new(layers.wifi_modal, None, (0, 0)),
            panel: LayerSlot::new(layers.panel, None, sizes.panel),
            launcher: LayerSlot::new(
                layers.launcher,
                SurfaceMemory::new(Reuse::DoubleBuffer),
                sizes.launcher,
            ),
            calendar: LayerSlot::new(layers.calendar, None, sizes.calendar),
            workspace: LayerSlot::new(layers.workspace, None, sizes.workspace),
            network: LayerSlot::new(layers.network, None, sizes.network),
            notification: LayerSlot::new(layers.notification, None, sizes.notification),
            lost: false,
            rebuild_attempts: 0,
        }
    }

    /// Takes a new set of layers. The old ones are dropped here, before
    /// `reset` gives their buffers back.
    pub(crate) fn replace_layers(&mut self, layers: Layers) {
        self.desktop.layer = layers.desktop;
        self.desktop_menu.layer = layers.desktop_menu;
        self.wifi_modal.layer = layers.wifi_modal;
        self.panel.layer = layers.panel;
        self.launcher.layer = layers.launcher;
        self.calendar.layer = layers.calendar;
        self.workspace.layer = layers.workspace;
        self.network.layer = layers.network;
        self.notification.layer = layers.notification;
    }

    /// Fresh surfaces know nothing: none is configured, none has a buffer.
    /// The sizes stay until the next configure.
    pub(crate) fn reset(&mut self) {
        let all = [
            &mut self.desktop.configured,
            &mut self.desktop_menu.configured,
            &mut self.panel.configured,
            &mut self.launcher.configured,
            &mut self.calendar.configured,
            &mut self.workspace.configured,
            &mut self.network.configured,
            &mut self.notification.configured,
            &mut self.wifi_modal.configured,
        ];
        for configured in all {
            *configured = false;
        }
        self.desktop.buffer.release();
        self.desktop_menu.buffer.release();
        self.panel.buffer.release();
        self.launcher.buffer.release();
        self.calendar.buffer.release();
        self.workspace.buffer.release();
        self.network.buffer.release();
        self.notification.buffer.release();
        self.wifi_modal.buffer.release();
    }
}
