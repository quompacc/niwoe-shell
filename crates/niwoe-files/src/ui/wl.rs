//! The Wayland connection and its event handlers.

use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::{
    wl_buffer::{self, WlBuffer},
    wl_callback::{self, WlCallback},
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
use wayland_protocols::xdg::activation::v1::client::{
    xdg_activation_token_v1::{self, XdgActivationTokenV1},
    xdg_activation_v1::XdgActivationV1,
};
use wayland_protocols::xdg::shell::client::{
    xdg_surface::{self, XdgSurface},
    xdg_toplevel::{self, XdgToplevel},
    xdg_wm_base::{self, XdgWmBase},
};

use super::Ui;
use niwoe_sys::activation::Activation;
use niwoe_sys::hidpi::{ScaleHandler, ScaleManager};

/// evdev code of the main button.
const BTN_LEFT: u32 = 0x110;
const BTN_RIGHT: u32 = 0x111;
/// evdev codes of the wheel's button and the side buttons.
const BTN_MIDDLE: u32 = 0x112;
const BTN_SIDE: u32 = 0x113;
const BTN_EXTRA: u32 = 0x114;
/// What one step of a wheel reports (niri: 15).
const WHEEL_REPORT: f64 = 15.0;

/// The buttons beside the main one.
pub enum Other {
    Right,
    Middle,
    Back,
    Forward,
}

pub struct Wl {
    pub conn: Connection,
    pub qh: QueueHandle<Ui>,
    pub compositor: WlCompositor,
    pub shm: WlShm,
    pub wm_base: XdgWmBase,
    pub seat: Option<WlSeat>,
    pointer: Option<WlPointer>,
    keyboard: Option<WlKeyboard>,
    pub effects: Option<ExtBackgroundEffectManagerV1>,
    /// The compositor blurs (announced after binding).
    pub blur: bool,
    cursor_shapes: Option<WpCursorShapeManagerV1>,
    cursor: Option<WpCursorShapeDeviceV1>,
    /// The serial of the pointer's entry.
    entered: u32,
    pub scales: ScaleManager,
    pub activation: Activation,
    pub data: Option<WlDataDeviceManager>,
}

impl Wl {
    /// Connect and bind what the window needs.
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
            effects: globals.bind(&qh, 1..=1, ()).ok(),
            blur: false,
            cursor_shapes: globals.bind(&qh, 1..=1, ()).ok(),
            cursor: None,
            entered: 0,
            scales: ScaleManager::bind(&globals, &qh),
            activation: Activation::bind(&globals, &qh),
            data: globals.bind(&qh, 1..=3, ()).ok(),
            conn,
            qh,
        };
        Ok((wl, queue))
    }

    pub fn set_cursor(&self, shape: Shape) {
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

impl ScaleHandler for Ui {
    fn surface_scale_changed(&mut self, _: &QueueHandle<Self>, _: &WlSurface) {
        self.window.rescaled();
        self.draw();
    }
}

niwoe_sys::delegate_hidpi!(Ui);

impl Dispatch<XdgActivationTokenV1, ()> for Ui {
    fn event(
        state: &mut Self,
        object: &XdgActivationTokenV1,
        event: xdg_activation_token_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_activation_token_v1::Event::Done { token } = event {
            object.destroy();
            state.start(Some(&token));
        }
    }
}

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
        let wl = &mut state.wl;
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
        if state.clipboard.device.is_none() {
            state.clipboard.device = wl.data.as_ref().map(|d| d.get_data_device(seat, qh, ()));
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
                surface_x,
                surface_y,
                ..
            } => {
                state.wl.entered = serial;
                state.wl.set_cursor(Shape::Default);
                state.window.forget_edge();
                state.pointer_moved(surface_x, surface_y);
            }
            wl_pointer::Event::Leave { .. } => state.pointer_left(),
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => state.pointer_moved(surface_x, surface_y),
            wl_pointer::Event::Button {
                serial,
                button: BTN_LEFT,
                state: WEnum::Value(pressed),
                ..
            } => {
                state.serial = serial;
                state.button(serial, pressed == wl_pointer::ButtonState::Pressed);
            }
            wl_pointer::Event::Button {
                serial,
                button,
                state: WEnum::Value(wl_pointer::ButtonState::Pressed),
                ..
            } => {
                state.serial = serial;
                match button {
                    BTN_RIGHT => state.other_button(Other::Right),
                    BTN_MIDDLE => state.other_button(Other::Middle),
                    BTN_SIDE => state.other_button(Other::Back),
                    BTN_EXTRA => state.other_button(Other::Forward),
                    _ => {}
                }
            }
            wl_pointer::Event::Axis {
                axis: WEnum::Value(wl_pointer::Axis::VerticalScroll),
                value,
                ..
            } => state.wheel(value / WHEEL_REPORT),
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
            wl_keyboard::Event::Leave { .. } => state.keyboard.stop_repeat(&state.handle, None),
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
                state.serial = serial;
                if pressed == wl_keyboard::KeyState::Pressed {
                    state.key_pressed(key);
                } else {
                    state.keyboard.stop_repeat(&state.handle, Some(key));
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

impl Dispatch<XdgSurface, ()> for Ui {
    fn event(
        state: &mut Self,
        _: &XdgSurface,
        event: xdg_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            state.window.configure(serial, &mut state.app);
            state.redraw();
        }
    }
}

impl Dispatch<XdgToplevel, ()> for Ui {
    fn event(
        state: &mut Self,
        _: &XdgToplevel,
        event: xdg_toplevel::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if niwoe_client::window::heard(&mut state.app.frame, &event) {
            state.app.arrange();
            state.redraw();
        }
        match event {
            xdg_toplevel::Event::Configure { width, height, .. } => {
                state.window.pending = (width, height);
            }
            xdg_toplevel::Event::ConfigureBounds { width, height } => {
                state.window.bounds = (width, height);
            }
            xdg_toplevel::Event::Close => state.apply(super::app::Action::Close, None),
            _ => {}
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
            state.window.released(buffer);
            state.draw();
        }
    }
}

impl Dispatch<WlCallback, ()> for Ui {
    fn event(
        state: &mut Self,
        _: &WlCallback,
        event: wl_callback::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_callback::Event::Done { .. } = event {
            state.window.frame();
            state.draw();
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
            state.wl.blur = blur;
        }
    }
}

impl Dispatch<WlSurface, ()> for Ui {
    fn event(
        _: &mut Self,
        _: &WlSurface,
        _: <WlSurface as Proxy>::Event,
        _: &(),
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

delegate_noop!(Ui: WlCompositor);
delegate_noop!(Ui: ignore WlDataDeviceManager);
delegate_noop!(Ui: WlRegion);
delegate_noop!(Ui: WlShmPool);
delegate_noop!(Ui: WpCursorShapeManagerV1);
delegate_noop!(Ui: WpCursorShapeDeviceV1);
delegate_noop!(Ui: XdgActivationV1);
