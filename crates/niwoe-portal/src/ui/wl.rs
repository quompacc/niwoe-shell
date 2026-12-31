//! The Wayland connection of the window side and its event handlers.
//! Connected on the first dialog, kept while the portal runs.

use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::{
    wl_buffer::{self, WlBuffer},
    wl_compositor::WlCompositor,
    wl_data_device_manager::WlDataDeviceManager,
    wl_keyboard::{self, WlKeyboard},
    wl_pointer::{self, WlPointer},
    wl_region::WlRegion,
    wl_registry::WlRegistry,
    wl_seat::{self, WlSeat},
    wl_shm::WlShm,
    wl_shm_pool::WlShmPool,
    wl_surface::WlSurface,
};
use wayland_client::{delegate_noop, Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum};
use wayland_protocols::ext::background_effect::v1::client::{
    ext_background_effect_manager_v1::{self, Capability, ExtBackgroundEffectManagerV1},
    ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1,
};
use wayland_protocols::wp::cursor_shape::v1::client::{
    wp_cursor_shape_device_v1::{Shape, WpCursorShapeDeviceV1},
    wp_cursor_shape_manager_v1::WpCursorShapeManagerV1,
};
use wayland_protocols::xdg::dialog::v1::client::{
    xdg_dialog_v1::XdgDialogV1, xdg_wm_dialog_v1::XdgWmDialogV1,
};
use wayland_protocols::xdg::foreign::zv2::client::{
    zxdg_imported_v2::{self, ZxdgImportedV2},
    zxdg_importer_v2::ZxdgImporterV2,
};
use wayland_protocols::xdg::shell::client::{
    xdg_surface::{self, XdgSurface},
    xdg_toplevel::{self, XdgToplevel},
    xdg_wm_base::{self, XdgWmBase},
};

use super::Ui;
use niwoe_sys::hidpi::{ScaleHandler, ScaleManager};

/// evdev code of the main button.
const BTN_LEFT: u32 = 0x110;
/// evdev code of the second button (context menu).
const BTN_RIGHT: u32 = 0x111;
/// Pixels one step of a wheel reports (niri: 15) and how far the dialog
/// scrolls for it.
const WHEEL_REPORT: f64 = 15.0;

pub struct Wl {
    pub conn: Connection,
    pub qh: QueueHandle<Ui>,
    pub compositor: WlCompositor,
    pub shm: WlShm,
    pub wm_base: XdgWmBase,
    pub seat: Option<WlSeat>,
    pointer: Option<WlPointer>,
    keyboard: Option<WlKeyboard>,
    /// xdg-foreign v2 (niri offers no v1).
    pub importer: Option<ZxdgImporterV2>,
    pub effects: Option<ExtBackgroundEffectManagerV1>,
    /// The compositor blurs (announced after binding).
    pub blur: bool,
    cursor_shapes: Option<WpCursorShapeManagerV1>,
    cursor: Option<WpCursorShapeDeviceV1>,
    pub dialogs: Option<XdgWmDialogV1>,
    pub scales: ScaleManager,
    pub data: Option<WlDataDeviceManager>,
}

impl Wl {
    /// Connect and bind what the dialogs need; the queue goes into the
    /// event loop.
    pub fn connect() -> Result<(Wl, EventQueue<Ui>), String> {
        let conn = Connection::connect_to_env().map_err(|e| format!("connect: {e}"))?;
        let (globals, queue) =
            registry_queue_init::<Ui>(&conn).map_err(|e| format!("registry: {e}"))?;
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
            importer: globals.bind(&qh, 1..=1, ()).ok(),
            effects: globals.bind(&qh, 1..=1, ()).ok(),
            blur: false,
            cursor_shapes: globals.bind(&qh, 1..=1, ()).ok(),
            cursor: None,
            dialogs: globals.bind(&qh, 1..=1, ()).ok(),
            scales: ScaleManager::bind(&globals, &qh),
            data: globals.bind(&qh, 1..=3, ()).ok(),
            conn,
            qh,
        };
        if wl.importer.is_none() {
            tracing::info!("no xdg-foreign v2: dialogs open without parent");
        }
        Ok((wl, queue))
    }

    pub fn flush(&self) {
        if let Err(e) = self.conn.flush() {
            tracing::warn!("wayland flush: {e}");
        }
    }
}

fn window_of(surface: &WlSurface) -> Option<u32> {
    surface.data::<u32>().copied()
}

impl ScaleHandler for Ui {
    fn surface_scale_changed(&mut self, _: &QueueHandle<Self>, surface: &WlSurface) {
        if let Some(id) = window_of(surface) {
            self.rescaled(id);
        }
    }
}

niwoe_sys::delegate_hidpi!(Ui);

impl Dispatch<WlRegistry, GlobalListContents> for Ui {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WlSeat, ()> for Ui {
    fn event(
        state: &mut Self,
        seat: &WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(caps),
        } = event
        else {
            return;
        };
        let Some(wl) = state.wl.as_mut() else { return };
        if caps.contains(wl_seat::Capability::Pointer) && wl.pointer.is_none() {
            let pointer = seat.get_pointer(qh, ());
            wl.cursor = wl
                .cursor_shapes
                .as_ref()
                .map(|shapes| shapes.get_pointer(&pointer, qh, ()));
            wl.pointer = Some(pointer);
        }
        if caps.contains(wl_seat::Capability::Keyboard) && wl.keyboard.is_none() {
            wl.keyboard = Some(seat.get_keyboard(qh, ()));
        }
    }
}

impl Ui {
    /// Over the edge of a column the pointer shows that it can be pulled.
    fn show_pointer(&mut self) {
        let mut edge = false;
        self.with_window(self.pointer.window, |w, _, _| {
            edge = w.dialog.hot_edge().is_some()
        });
        let shape = if edge {
            Shape::EwResize
        } else {
            Shape::Default
        };
        let cursor = self.wl.as_ref().and_then(|wl| wl.cursor.as_ref());
        if let Some(cursor) = cursor.filter(|_| self.pointer.shape != Some(shape)) {
            cursor.set_shape(self.pointer.entered, shape);
            self.pointer.shape = Some(shape);
        }
    }
}

impl Dispatch<WlPointer, ()> for Ui {
    fn event(
        state: &mut Self,
        _: &WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_pointer::Event::Enter {
                serial,
                surface,
                surface_x,
                surface_y,
            } => {
                state.pointer.window = window_of(&surface);
                state.pointer.entered = serial;
                state.pointer.shape = None;
                state.pointer_moved(surface_x, surface_y);
                state.show_pointer();
            }
            wl_pointer::Event::Leave { .. } => state.pointer_left(),
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => {
                state.pointer_moved(surface_x, surface_y);
                state.show_pointer();
            }
            wl_pointer::Event::Button {
                serial,
                time,
                button: BTN_LEFT,
                state: WEnum::Value(pressed),
            } => state.pointer_button(serial, time, pressed == wl_pointer::ButtonState::Pressed),
            wl_pointer::Event::Button {
                button: BTN_RIGHT,
                state: WEnum::Value(wl_pointer::ButtonState::Pressed),
                ..
            } => state.pointer_context(),
            wl_pointer::Event::Axis {
                axis: WEnum::Value(wl_pointer::Axis::VerticalScroll),
                value,
                ..
            } => {
                let step = niwoe_tokens::FileDialog::DEFAULT.wheel_step;
                state.pointer_wheel(value * step / WHEEL_REPORT);
            }
            _ => {}
        }
    }
}

impl Dispatch<WlKeyboard, ()> for Ui {
    fn event(
        state: &mut Self,
        _: &WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_keyboard::Event::Keymap {
                format: WEnum::Value(wl_keyboard::KeymapFormat::XkbV1),
                fd,
                size,
            } => state.keyboard.keymap(&fd, size),
            wl_keyboard::Event::Enter { surface, .. } => {
                state.keyboard_window = window_of(&surface);
            }
            wl_keyboard::Event::Leave { .. } => {
                state.keyboard_window = None;
                state.keyboard.stop_repeat(&state.handle, None);
            }
            wl_keyboard::Event::Modifiers {
                mods_depressed,
                mods_latched,
                mods_locked,
                group,
                ..
            } => state
                .keyboard
                .modifiers(mods_depressed, mods_latched, mods_locked, group),
            wl_keyboard::Event::RepeatInfo { rate, delay } => {
                state.keyboard.rate = rate;
                state.keyboard.delay = delay;
            }
            wl_keyboard::Event::Key {
                serial,
                key,
                state: WEnum::Value(pressed),
                ..
            } => {
                state.clipboard.serial = serial;
                if pressed == wl_keyboard::KeyState::Pressed {
                    state.key_pressed(key);
                } else {
                    state.key_released(key);
                }
            }
            // The keymap's descriptor is closed when the event drops.
            _ => {}
        }
    }
}

impl Dispatch<XdgWmBase, ()> for Ui {
    fn event(
        _: &mut Self,
        wm_base: &XdgWmBase,
        event: xdg_wm_base::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            wm_base.pong(serial);
        }
    }
}

impl Dispatch<XdgSurface, u32> for Ui {
    fn event(
        state: &mut Self,
        _: &XdgSurface,
        event: xdg_surface::Event,
        id: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            state.with_window(Some(*id), |w, wl, icons| w.configure(serial, wl, icons));
        }
    }
}

impl Dispatch<XdgToplevel, u32> for Ui {
    fn event(
        state: &mut Self,
        _: &XdgToplevel,
        event: xdg_toplevel::Event,
        id: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            xdg_toplevel::Event::Configure { width, height, .. } => {
                state.with_window(Some(*id), |w, _, _| w.pending = (width, height));
            }
            xdg_toplevel::Event::ConfigureBounds { width, height } => {
                state.with_window(Some(*id), |w, _, _| w.bounds = (width, height));
            }
            xdg_toplevel::Event::Close => {
                tracing::info!(id, "closed by the compositor");
                state.finish(*id, crate::portal::Answer::Cancelled);
            }
            _ => {}
        }
    }
}

impl Dispatch<ZxdgImportedV2, u32> for Ui {
    fn event(
        state: &mut Self,
        _: &ZxdgImportedV2,
        event: zxdg_imported_v2::Event,
        id: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zxdg_imported_v2::Event::Destroyed = event {
            state.with_window(Some(*id), |w, _, _| w.parent_gone());
        }
    }
}

impl Dispatch<WlBuffer, ()> for Ui {
    fn event(
        state: &mut Self,
        buffer: &WlBuffer,
        event: wl_buffer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_buffer::Event::Release = event {
            state.buffer_released(buffer);
        }
    }
}

impl Dispatch<ExtBackgroundEffectManagerV1, ()> for Ui {
    fn event(
        state: &mut Self,
        _: &ExtBackgroundEffectManagerV1,
        event: ext_background_effect_manager_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let ext_background_effect_manager_v1::Event::Capabilities { flags } = event {
            let blur = flags
                .into_result()
                .is_ok_and(|flags| flags.contains(Capability::Blur));
            if let Some(wl) = state.wl.as_mut() {
                wl.blur = blur;
            }
        }
    }
}

impl Dispatch<WlSurface, u32> for Ui {
    fn event(
        _: &mut Self,
        _: &WlSurface,
        _: <WlSurface as Proxy>::Event,
        _: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WlShm, ()> for Ui {
    fn event(
        _: &mut Self,
        _: &WlShm,
        _: <WlShm as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ExtBackgroundEffectSurfaceV1, ()> for Ui {
    fn event(
        _: &mut Self,
        _: &ExtBackgroundEffectSurfaceV1,
        _: <ExtBackgroundEffectSurfaceV1 as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<XdgDialogV1, ()> for Ui {
    fn event(
        _: &mut Self,
        _: &XdgDialogV1,
        _: <XdgDialogV1 as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(Ui: WlCompositor);
delegate_noop!(Ui: ignore WlDataDeviceManager);
delegate_noop!(Ui: WlRegion);
delegate_noop!(Ui: WlShmPool);
delegate_noop!(Ui: ZxdgImporterV2);
delegate_noop!(Ui: WpCursorShapeManagerV1);
delegate_noop!(Ui: WpCursorShapeDeviceV1);
delegate_noop!(Ui: XdgWmDialogV1);
