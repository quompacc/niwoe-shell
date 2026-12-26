//! The Wayland connection and its event handlers.

use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::{
    wl_buffer::{self, WlBuffer},
    wl_callback::{self, WlCallback},
    wl_compositor::WlCompositor,
    wl_keyboard::{self, WlKeyboard},
    wl_pointer::{self, WlPointer},
    wl_region::WlRegion,
    wl_registry::WlRegistry,
    wl_seat::{self, WlSeat},
    wl_shm::WlShm,
    wl_shm_pool::WlShmPool,
    wl_subcompositor::WlSubcompositor,
    wl_subsurface::WlSubsurface,
    wl_surface::WlSurface,
};
use wayland_client::{delegate_noop, Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum};
use wayland_protocols::wp::cursor_shape::v1::client::{
    wp_cursor_shape_device_v1::{Shape, WpCursorShapeDeviceV1},
    wp_cursor_shape_manager_v1::WpCursorShapeManagerV1,
};
use wayland_protocols::xdg::shell::client::{
    xdg_surface::{self, XdgSurface},
    xdg_toplevel::{self, XdgToplevel},
    xdg_wm_base::{self, XdgWmBase},
};

use crate::picture::app::{App, Configure};
use niwoe_sys::hidpi::{ScaleHandler, ScaleManager};

/// evdev code of the main button.
const BTN_LEFT: u32 = 0x110;
/// What one step of a wheel reports in niri.
const WHEEL_REPORT: f64 = 15.0;

pub struct Wl {
    pub conn: Connection,
    pub qh: QueueHandle<App>,
    pub compositor: WlCompositor,
    pub subcompositor: WlSubcompositor,
    pub shm: WlShm,
    pub wm_base: XdgWmBase,
    pub seat: Option<WlSeat>,
    pointer: Option<WlPointer>,
    keyboard: Option<WlKeyboard>,
    shapes: Option<WpCursorShapeManagerV1>,
    cursor: Option<WpCursorShapeDeviceV1>,
    pub scales: ScaleManager,
}

impl Wl {
    pub fn connect() -> Result<(Wl, EventQueue<App>), String> {
        let conn = Connection::connect_to_env().map_err(|e| format!("connect: {e}"))?;
        let (globals, queue) =
            registry_queue_init::<App>(&conn).map_err(|e| format!("registry: {e}"))?;
        let qh = queue.handle();
        let need = |what: &str| format!("compositor offers no {what}");
        let wl = Wl {
            compositor: globals
                .bind(&qh, 4..=6, ())
                .map_err(|_| need("wl_compositor"))?,
            subcompositor: globals
                .bind(&qh, 1..=1, ())
                .map_err(|_| need("wl_subcompositor"))?,
            shm: globals.bind(&qh, 1..=1, ()).map_err(|_| need("wl_shm"))?,
            wm_base: globals
                .bind(&qh, 1..=6, ())
                .map_err(|_| need("xdg_wm_base"))?,
            seat: globals.bind(&qh, 1..=7, ()).ok(),
            pointer: None,
            keyboard: None,
            shapes: globals.bind(&qh, 1..=1, ()).ok(),
            cursor: None,
            scales: ScaleManager::bind(&globals, &qh),
            conn,
            qh,
        };
        Ok((wl, queue))
    }

    pub fn set_cursor(&self, serial: u32, shape: Shape) {
        if let Some(cursor) = &self.cursor {
            cursor.set_shape(serial, shape);
        }
    }
}

impl ScaleHandler for App {
    fn surface_scale_changed(&mut self, _: &QueueHandle<Self>, surface: &WlSurface) {
        self.rescaled(surface);
    }
}

niwoe_sys::delegate_hidpi!(App);

impl Dispatch<WlRegistry, GlobalListContents> for App {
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

impl Dispatch<WlCallback, ()> for App {
    fn event(
        state: &mut Self,
        _: &WlCallback,
        event: wl_callback::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_callback::Event::Done { .. } = event {
            state.seen = true;
            state.next_frame();
        }
    }
}

impl Dispatch<WlSeat, ()> for App {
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
                .shapes
                .as_ref()
                .map(|shapes| shapes.get_pointer(&pointer, qh, ()));
            wl.pointer = Some(pointer);
        }
        if caps.contains(wl_seat::Capability::Keyboard) && wl.keyboard.is_none() {
            wl.keyboard = Some(seat.get_keyboard(qh, ()));
        }
    }
}

impl Dispatch<WlPointer, ()> for App {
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
            } => state.pointer_entered(serial, surface_x, surface_y),
            wl_pointer::Event::Leave { .. } => state.pointer_left(),
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => state.pointer_moved(surface_x, surface_y),
            wl_pointer::Event::Button {
                serial,
                time,
                button: BTN_LEFT,
                state: WEnum::Value(pressed),
            } => {
                if pressed == wl_pointer::ButtonState::Pressed {
                    state.pressed(serial, time);
                } else {
                    state.released();
                }
            }
            wl_pointer::Event::Axis {
                axis: WEnum::Value(wl_pointer::Axis::VerticalScroll),
                value,
                ..
            } => state.wheel(-value / WHEEL_REPORT),
            _ => {}
        }
    }
}

impl Dispatch<WlKeyboard, ()> for App {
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
            } => state.keys.keymap(&fd, size),
            wl_keyboard::Event::Leave { .. } => state.keys.stop(&state.handle),
            wl_keyboard::Event::Modifiers {
                mods_depressed,
                mods_latched,
                mods_locked,
                group,
                ..
            } => state
                .keys
                .modifiers(mods_depressed, mods_latched, mods_locked, group),
            wl_keyboard::Event::RepeatInfo { rate, delay } => state.keys.pace = (rate, delay),
            wl_keyboard::Event::Key {
                key,
                state: WEnum::Value(pressed),
                ..
            } => {
                if pressed == wl_keyboard::KeyState::Pressed {
                    state.key(key);
                } else {
                    state.keys.up(&state.handle, key);
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<XdgWmBase, ()> for App {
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

impl Dispatch<XdgSurface, ()> for App {
    fn event(
        state: &mut Self,
        surface: &XdgSurface,
        event: xdg_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            surface.ack_configure(serial);
            state.configured();
        }
    }
}

impl Dispatch<XdgToplevel, ()> for App {
    fn event(
        state: &mut Self,
        _: &XdgToplevel,
        event: xdg_toplevel::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            xdg_toplevel::Event::Configure {
                width,
                height,
                states,
            } => {
                let has = |what: xdg_toplevel::State| {
                    let (all, _) = states.as_chunks::<4>();
                    all.iter().any(|s| u32::from_ne_bytes(*s) == what as u32)
                };
                state.pending = Configure {
                    size: (width, height),
                    fullscreen: has(xdg_toplevel::State::Fullscreen),
                    maximized: has(xdg_toplevel::State::Maximized),
                    resizing: has(xdg_toplevel::State::Resizing),
                };
            }
            xdg_toplevel::Event::ConfigureBounds { width, height } => {
                state.bounds = (width, height);
            }
            xdg_toplevel::Event::Close => state.running = false,
            _ => {}
        }
    }
}

impl Dispatch<WlBuffer, ()> for App {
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

delegate_noop!(App: WlCompositor);
delegate_noop!(App: WlSubcompositor);
delegate_noop!(App: WlSubsurface);
delegate_noop!(App: ignore WlSurface);
delegate_noop!(App: ignore WlShm);
delegate_noop!(App: WlRegion);
delegate_noop!(App: WlShmPool);
delegate_noop!(App: WpCursorShapeManagerV1);
delegate_noop!(App: WpCursorShapeDeviceV1);
