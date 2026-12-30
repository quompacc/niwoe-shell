//! The connection to the compositor and what a window needs of it.

use std::cell::Cell;

use niwoe_sys::activation::Activation;
use niwoe_sys::hidpi::ScaleManager;
use wayland_client::globals::registry_queue_init;
use wayland_client::protocol::{
    wl_compositor::WlCompositor, wl_data_device::WlDataDevice,
    wl_data_device_manager::WlDataDeviceManager, wl_data_offer::WlDataOffer,
    wl_keyboard::WlKeyboard, wl_pointer::WlPointer, wl_seat::WlSeat, wl_shm::WlShm,
};
use wayland_client::{Connection, EventQueue, QueueHandle};
use wayland_protocols::ext::background_effect::v1::client::ext_background_effect_manager_v1::ExtBackgroundEffectManagerV1;
use wayland_protocols::wp::cursor_shape::v1::client::{
    wp_cursor_shape_device_v1::{Shape, WpCursorShapeDeviceV1},
    wp_cursor_shape_manager_v1::WpCursorShapeManagerV1,
};
use wayland_protocols::xdg::shell::client::xdg_wm_base::XdgWmBase;

use crate::program::Wired;

pub struct Wl<U: 'static> {
    pub conn: Connection,
    pub qh: QueueHandle<U>,
    pub compositor: WlCompositor,
    pub shm: WlShm,
    pub(crate) wm_base: XdgWmBase,
    pub seat: Option<WlSeat>,
    pub(crate) pointer: Option<WlPointer>,
    pub(crate) keyboard: Option<WlKeyboard>,
    pub(crate) effects: Option<ExtBackgroundEffectManagerV1>,
    /// The compositor blurs (announced after binding).
    pub blur: bool,
    pub(crate) cursor_shapes: Option<WpCursorShapeManagerV1>,
    pub(crate) cursor: Option<WpCursorShapeDeviceV1>,
    /// The serial of the pointer's entry, and the shape it has since.
    pub(crate) entered: u32,
    pub(crate) shape: Cell<Option<Shape>>,
    /// The scrolling comes from a wheel, not from a touchpad.
    pub(crate) by_wheel: bool,
    pub(crate) scales: ScaleManager,
    pub(crate) activation: Activation,
    /// Programs that wait for the leave to come to the front.
    pub(crate) starting: Vec<std::process::Command>,
    pub data: Option<WlDataDeviceManager>,
    /// The seat's clipboard, and what is in it.
    pub clipboard: Option<WlDataDevice>,
    pub offer: Option<WlDataOffer>,
}

impl<U: Wired> Wl<U> {
    /// Connect and bind what the window needs.
    pub fn connect() -> Result<(Wl<U>, EventQueue<U>), String> {
        let conn = Connection::connect_to_env().map_err(|e| format!("connect: {e}"))?;
        let (globals, queue) =
            registry_queue_init::<U>(&conn).map_err(|e| format!("registry: {e}"))?;
        let qh = queue.handle();
        let need = |what: &str| format!("compositor offers no {what}");
        let wl = Wl {
            compositor: globals
                .bind(&qh, 4..=6, ())
                .map_err(|_| need("wl_compositor"))?,
            shm: globals.bind(&qh, 1..=1, ()).map_err(|_| need("wl_shm"))?,
            wm_base: globals
                .bind(&qh, 1..=6, ())
                .map_err(|_| need("xdg_wm_base"))?,
            seat: globals.bind(&qh, 1..=7, ()).ok(),
            pointer: None,
            keyboard: None,
            effects: globals.bind(&qh, 1..=1, ()).ok(),
            blur: false,
            cursor_shapes: globals.bind(&qh, 1..=1, ()).ok(),
            cursor: None,
            entered: 0,
            shape: Cell::new(None),
            by_wheel: false,
            scales: ScaleManager::bind(&globals, &qh),
            activation: Activation::bind(&globals, &qh),
            starting: Vec::new(),
            data: globals.bind(&qh, 1..=3, ()).ok(),
            clipboard: None,
            offer: None,
            conn,
            qh,
        };
        Ok((wl, queue))
    }
}

impl<U> Wl<U> {
    pub(crate) fn set_cursor(&self, shape: Shape) {
        if self.shape.replace(Some(shape)) == Some(shape) {
            return;
        }
        if let Some(cursor) = &self.cursor {
            cursor.set_shape(self.entered, shape);
        }
    }

    pub fn flush(&self) {
        if let Err(e) = self.conn.flush() {
            tracing::warn!("wayland flush: {e}");
        }
    }
}
