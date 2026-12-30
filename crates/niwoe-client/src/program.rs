//! A program with one window: what happens, told to it in its own words.
//!
//! `impl Program for Ui` and [`niwoe_client::program!`](crate::program!)
//! make the whole of it; [`run`] is its loop.

use niwoe_scene::keys::{self, Key};
use niwoe_scene::window::Buttons;
use smithay_client_toolkit::reexports::calloop::channel::{channel, Event, Sender};
use smithay_client_toolkit::reexports::calloop::{EventLoop, LoopHandle};
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;
use wayland_client::globals::GlobalListContents;
use wayland_client::protocol::{
    wl_buffer::{self, WlBuffer},
    wl_callback::{self, WlCallback},
    wl_compositor::WlCompositor,
    wl_data_device::WlDataDevice,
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
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle, WEnum};
use wayland_protocols::ext::background_effect::v1::client::{
    ext_background_effect_manager_v1::{self, Capability, ExtBackgroundEffectManagerV1},
    ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1,
};
use wayland_protocols::wp::cursor_shape::v1::client::{
    wp_cursor_shape_device_v1::{Shape, WpCursorShapeDeviceV1},
    wp_cursor_shape_manager_v1::WpCursorShapeManagerV1,
};
use wayland_protocols::wp::fractional_scale::v1::client::{
    wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
    wp_fractional_scale_v1::WpFractionalScaleV1,
};
use wayland_protocols::wp::viewporter::client::{
    wp_viewport::WpViewport, wp_viewporter::WpViewporter,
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

use crate::keyboard::Keyboard;
use crate::pane::Pane;
use crate::wl::Wl;

/// evdev codes of a mouse's buttons.
const BTN_LEFT: u32 = 0x110;
const BTN_RIGHT: u32 = 0x111;
const BTN_MIDDLE: u32 = 0x112;
const BTN_SIDE: u32 = 0x113;
const BTN_EXTRA: u32 = 0x114;
/// What one step of a wheel reports (niri: 15).
const WHEEL_REPORT: f64 = 15.0;

/// The buttons beside the main one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Other {
    Right,
    Middle,
    Back,
    Forward,
}

/// Something was scrolled.
#[derive(Debug, Clone, Copy)]
pub struct Scroll {
    pub sideways: bool,
    /// In pixels.
    pub by: f64,
    /// By a wheel, not on a touchpad.
    pub wheel: bool,
}

impl Scroll {
    /// In steps of a wheel, however it was scrolled.
    pub fn steps(self) -> f64 {
        self.by / WHEEL_REPORT
    }
}

/// The parts a window's events go to.
pub struct Parts<'a, U: 'static> {
    pub wl: &'a mut Wl<U>,
    pub pane: &'a mut Pane,
    pub keyboard: &'a mut Keyboard,
    pub handle: &'a LoopHandle<'static, U>,
    /// The window's own buttons.
    pub buttons: &'a mut Buttons,
    /// The last press of a button or key.
    pub serial: &'a mut u32,
}

/// What a program answers. There is no answer for it where one is easily
/// forgotten: a mouse has more than one button in every window.
pub trait Program: Sized + 'static {
    fn parts(&mut self) -> Parts<'_, Self>;
    fn running(&self) -> bool;
    /// Draw if anything changed.
    fn draw(&mut self);
    fn resized(&mut self, width: i32, height: i32);
    /// The window's own buttons are others now.
    fn rearrange(&mut self) {}
    fn close(&mut self);
    /// The compositor lets a program that starts come to the front.
    fn may_start(&mut self, token: &str) {
        self.start(Some(token));
    }
    /// Start a program once the compositor lets it come to the front.
    fn launch(&mut self, command: std::process::Command)
    where
        Self: Wired,
    {
        self.parts().wl.starting.push(command);
        if !self.may_ask() {
            self.start(None);
        }
    }
    /// Ask for the leave; `false` when there is none to get.
    fn may_ask(&mut self) -> bool
    where
        Self: Wired,
    {
        let Parts {
            wl, pane, serial, ..
        } = self.parts();
        wl.activation
            .ask(&wl.qh, wl.seat.as_ref(), *serial, &pane.surface)
    }
    fn start(&mut self, token: Option<&str>) {
        for command in self.parts().wl.starting.drain(..) {
            crate::start::run(command, token);
        }
    }

    /// Somebody is at the machine.
    fn touched(&mut self) {}
    fn pointer_moved(&mut self, x: f64, y: f64);
    fn pointer_left(&mut self);
    /// What the pointer shows inside the window.
    fn cursor(&self) -> Shape {
        Shape::Default
    }
    fn button(&mut self, serial: u32, time: u32, pressed: bool);
    fn other_button(&mut self, which: Other, pressed: bool);
    /// The wheel went up or down; whether that changed anything.
    fn wheel(&mut self, steps: f64) -> bool;
    /// For a program that tells the wheel from a touchpad, or goes sideways.
    fn scrolled(&mut self, scroll: Scroll) {
        if !scroll.sideways && self.wheel(scroll.steps()) {
            self.redraw();
        }
    }
    fn typed(&mut self, key: Key, text: String);
    /// Whether `key` repeats while it is held.
    fn repeats(&self, key: Key) -> bool {
        keys::repeats(key)
    }

    fn redraw(&mut self) {
        self.parts().pane.changed();
        self.draw();
    }
}

/// A program the connection can speak to: what [`crate::program!`] makes.
macro_rules! wired {
    ($($object:ty: $data:ty),* $(,)?) => {
        pub trait Wired: Program $(+ Dispatch<$object, $data>)* {}
        impl<U: Program $(+ Dispatch<$object, $data>)*> Wired for U {}
    };
}

wired!(
    WlRegistry: GlobalListContents,
    WlCompositor: (),
    WlShm: (),
    WlShmPool: (),
    WlBuffer: (),
    WlSurface: (),
    WlRegion: (),
    WlCallback: (),
    WlSeat: (),
    WlPointer: (),
    WlKeyboard: (),
    WlDataDeviceManager: (),
    WlDataDevice: (),
    WpCursorShapeManagerV1: (),
    WpCursorShapeDeviceV1: (),
    WpFractionalScaleManagerV1: (),
    WpFractionalScaleV1: niwoe_sys::hidpi::ScaleData,
    WpViewporter: (),
    WpViewport: (),
    XdgActivationV1: (),
    XdgActivationTokenV1: (),
    XdgWmBase: (),
    XdgSurface: (),
    XdgToplevel: (),
    ExtBackgroundEffectManagerV1: (),
    ExtBackgroundEffectSurfaceV1: (),
);

/// Where [`crate::program!`] sends a window's events.
pub struct Events;

/// Connect `$ui`, a [`Program`], to its window.
#[macro_export]
macro_rules! program {
    ($ui:ty) => {
        niwoe_sys::delegate_hidpi!($ui);
        impl niwoe_sys::hidpi::ScaleHandler for $ui {
            fn surface_scale_changed(
                &mut self,
                _: &$crate::program::reexports::QueueHandle<Self>,
                _: &$crate::program::reexports::WlSurface,
            ) {
                $crate::program::Program::parts(self).pane.measure();
                $crate::program::Program::redraw(self);
            }
        }
        $crate::program!(@send $ui, $crate::program::reexports::GlobalListContents: WlRegistry);
        $crate::program!(@send $ui, ():
            WlCompositor, WlShm, WlShmPool, WlBuffer, WlSurface, WlRegion, WlCallback, WlSeat,
            WlPointer, WlKeyboard, WlDataDeviceManager, WpCursorShapeManagerV1,
            WpCursorShapeDeviceV1, XdgActivationV1, XdgActivationTokenV1, XdgWmBase, XdgSurface,
            XdgToplevel, ExtBackgroundEffectManagerV1, ExtBackgroundEffectSurfaceV1);
    };
    (@send $ui:ty, $data:ty: $($object:ident),*) => {
        $($crate::program::reexports::delegate_dispatch!($ui: [
            $crate::program::reexports::$object: $data
        ] => $crate::program::Events);)*
    };
}

/// What [`crate::program!`] names.
pub mod reexports {
    pub use wayland_client::globals::GlobalListContents;
    pub use wayland_client::protocol::{
        wl_buffer::WlBuffer, wl_callback::WlCallback, wl_compositor::WlCompositor,
        wl_data_device_manager::WlDataDeviceManager, wl_keyboard::WlKeyboard,
        wl_pointer::WlPointer, wl_region::WlRegion, wl_registry::WlRegistry, wl_seat::WlSeat,
        wl_shm::WlShm, wl_shm_pool::WlShmPool, wl_surface::WlSurface,
    };
    pub use wayland_client::{delegate_dispatch, QueueHandle};
    pub use wayland_protocols::ext::background_effect::v1::client::{
        ext_background_effect_manager_v1::ExtBackgroundEffectManagerV1,
        ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1,
    };
    pub use wayland_protocols::wp::cursor_shape::v1::client::{
        wp_cursor_shape_device_v1::WpCursorShapeDeviceV1,
        wp_cursor_shape_manager_v1::WpCursorShapeManagerV1,
    };
    pub use wayland_protocols::xdg::activation::v1::client::{
        xdg_activation_token_v1::XdgActivationTokenV1, xdg_activation_v1::XdgActivationV1,
    };
    pub use wayland_protocols::xdg::shell::client::{
        xdg_surface::XdgSurface, xdg_toplevel::XdgToplevel, xdg_wm_base::XdgWmBase,
    };
}

/// `U`'s events of `$object` go to `$heard`.
macro_rules! hear {
    ($object:ty, |$ui:ident, $it:ident, $event:ident, $qh:ident| $heard:block) => {
        impl<U: Wired> Dispatch<$object, (), U> for Events {
            fn event(
                $ui: &mut U,
                $it: &$object,
                $event: <$object as wayland_client::Proxy>::Event,
                _: &(),
                _: &Connection,
                $qh: &QueueHandle<U>,
            ) $heard
        }
    };
}

/// Objects that say nothing we need.
macro_rules! silent {
    ($($object:ty: $data:ty),* $(,)?) => {
        $(impl<U: Program + Dispatch<$object, $data>> Dispatch<$object, $data, U> for Events {
            fn event(
                _: &mut U,
                _: &$object,
                _: <$object as wayland_client::Proxy>::Event,
                _: &$data,
                _: &Connection,
                _: &QueueHandle<U>,
            ) {
            }
        })*
    };
}

silent!(
    WlRegistry: GlobalListContents,
    WlCompositor: (),
    WlShm: (),
    WlShmPool: (),
    WlSurface: (),
    WlRegion: (),
    WlDataDeviceManager: (),
    WpCursorShapeManagerV1: (),
    WpCursorShapeDeviceV1: (),
    XdgActivationV1: (),
    ExtBackgroundEffectSurfaceV1: (),
);

hear!(WlSeat, |ui, seat, event, qh| {
    let wl_seat::Event::Capabilities {
        capabilities: WEnum::Value(caps),
    } = event
    else {
        return;
    };
    let wl = ui.parts().wl;
    if caps.contains(wl_seat::Capability::Pointer) && wl.pointer.is_none() {
        let pointer = seat.get_pointer(qh, ());
        let shapes = wl.cursor_shapes.as_ref();
        wl.cursor = shapes.map(|shapes| shapes.get_pointer(&pointer, qh, ()));
        wl.pointer = Some(pointer);
    }
    if caps.contains(wl_seat::Capability::Keyboard) && wl.keyboard.is_none() {
        wl.keyboard = Some(seat.get_keyboard(qh, ()));
    }
    if let (None, Some(data)) = (&wl.clipboard, &wl.data) {
        wl.clipboard = Some(data.get_data_device(seat, qh, ()));
    }
});

/// The pointer is at (x, y) of the surface.
fn point<U: Program>(ui: &mut U, x: f64, y: f64) {
    let parts = ui.parts();
    parts.pane.point(parts.buttons.free(), x, y);
    let (x, y) = parts.pane.zoom.point((x, y));
    ui.pointer_moved(x, y);
    show_cursor(ui);
}

fn show_cursor<U: Program>(ui: &mut U) {
    let inside = ui.cursor();
    let parts = ui.parts();
    parts.wl.set_cursor(parts.pane.edge().unwrap_or(inside));
}

fn pressed<U: Program>(ui: &mut U, code: u32, serial: u32, time: u32, down: bool) {
    ui.touched();
    let parts = ui.parts();
    *parts.serial = serial;
    if code == BTN_LEFT && down && parts.pane.resize(parts.wl, serial) {
        return;
    }
    match code {
        BTN_LEFT => ui.button(serial, time, down),
        BTN_RIGHT => ui.other_button(Other::Right, down),
        BTN_MIDDLE => ui.other_button(Other::Middle, down),
        BTN_SIDE => ui.other_button(Other::Back, down),
        BTN_EXTRA => ui.other_button(Other::Forward, down),
        _ => {}
    }
    show_cursor(ui);
}

hear!(WlPointer, |ui, _pointer, event, _qh| {
    use wl_pointer::Event;
    match event {
        Event::Enter {
            serial,
            surface_x,
            surface_y,
            ..
        } => {
            let parts = ui.parts();
            parts.wl.entered = serial;
            parts.wl.shape.set(None);
            parts.pane.forget_edge();
            point(ui, surface_x, surface_y);
        }
        Event::Leave { .. } => ui.pointer_left(),
        Event::Motion {
            surface_x,
            surface_y,
            ..
        } => point(ui, surface_x, surface_y),
        Event::Button {
            serial,
            time,
            button,
            state: WEnum::Value(state),
        } => {
            let down = state == wl_pointer::ButtonState::Pressed;
            pressed(ui, button, serial, time, down);
        }
        Event::AxisSource {
            axis_source: WEnum::Value(source),
        } => ui.parts().wl.by_wheel = source == wl_pointer::AxisSource::Wheel,
        Event::Axis {
            axis: WEnum::Value(axis),
            value,
            ..
        } => {
            let wheel = ui.parts().wl.by_wheel;
            ui.touched();
            ui.scrolled(Scroll {
                sideways: axis == wl_pointer::Axis::HorizontalScroll,
                by: value,
                wheel,
            });
            show_cursor(ui);
        }
        _ => {}
    }
});

fn key_pressed<U: Program>(ui: &mut U, code: u32) {
    ui.touched();
    let Some((key, text)) = ui.parts().keyboard.press(code) else {
        return;
    };
    let repeats = ui.repeats(key);
    let Parts {
        keyboard, handle, ..
    } = ui.parts();
    if repeats {
        keyboard.start_repeat(handle, code, |ui: &mut U, code| {
            let (key, text) = ui.parts().keyboard.translate(code);
            ui.typed(key, text);
        });
    } else {
        keyboard.stop_repeat(handle, None);
    }
    ui.typed(key, text);
}

hear!(WlKeyboard, |ui, _keyboard, event, _qh| {
    use wl_keyboard::Event;
    let Parts {
        keyboard,
        handle,
        serial: last,
        ..
    } = ui.parts();
    match event {
        // The keymap's descriptor is closed when the event drops.
        Event::Keymap {
            format: WEnum::Value(wl_keyboard::KeymapFormat::XkbV1),
            fd,
            size,
        } => keyboard.keymap(&fd, size),
        Event::Leave { .. } => keyboard.stop_repeat(handle, None),
        Event::Modifiers {
            mods_depressed,
            mods_latched,
            mods_locked,
            group,
            ..
        } => keyboard.modifiers(mods_depressed, mods_latched, mods_locked, group),
        Event::RepeatInfo { rate, delay } => (keyboard.rate, keyboard.delay) = (rate, delay),
        Event::Key {
            serial,
            key,
            state: WEnum::Value(state),
            ..
        } => {
            *last = serial;
            if state == wl_keyboard::KeyState::Pressed {
                key_pressed(ui, key);
            } else {
                keyboard.stop_repeat(handle, Some(key));
            }
        }
        _ => {}
    }
});

hear!(XdgActivationTokenV1, |ui, object, event, _qh| {
    if let xdg_activation_token_v1::Event::Done { token } = event {
        object.destroy();
        ui.may_start(&token);
    }
});

hear!(XdgWmBase, |_ui, wm_base, event, _qh| {
    if let xdg_wm_base::Event::Ping { serial } = event {
        wm_base.pong(serial);
    }
});

hear!(XdgSurface, |ui, _surface, event, _qh| {
    if let xdg_surface::Event::Configure { serial } = event {
        if let Some((width, height)) = ui.parts().pane.configure(serial) {
            ui.resized(width, height);
        }
        ui.redraw();
    }
});

hear!(XdgToplevel, |ui, _toplevel, event, _qh| {
    if crate::window::heard(ui.parts().buttons, &event) {
        ui.rearrange();
        ui.redraw();
    }
    match event {
        xdg_toplevel::Event::Configure { width, height, .. } => {
            ui.parts().pane.pending = (width, height);
        }
        xdg_toplevel::Event::ConfigureBounds { width, height } => {
            ui.parts().pane.bounds = (width, height);
        }
        xdg_toplevel::Event::Close => ui.close(),
        _ => {}
    }
});

hear!(WlBuffer, |ui, buffer, event, _qh| {
    if let wl_buffer::Event::Release = event {
        ui.parts().pane.released(buffer);
        ui.draw();
    }
});

hear!(WlCallback, |ui, _callback, event, _qh| {
    if let wl_callback::Event::Done { .. } = event {
        ui.parts().pane.frame();
        ui.draw();
    }
});

hear!(ExtBackgroundEffectManagerV1, |ui, _manager, event, _qh| {
    if let ext_background_effect_manager_v1::Event::Capabilities { flags } = event {
        let flags = flags.into_result();
        ui.parts().wl.blur = flags.is_ok_and(|flags| flags.contains(Capability::Blur));
    }
});

/// A channel whose messages reach `hear` in the loop.
pub fn channel_to<U: 'static, T: 'static>(
    handle: &LoopHandle<'static, U>,
    hear: impl Fn(&mut U, T) + 'static,
) -> Result<Sender<T>, String> {
    let (send, receive) = channel();
    handle
        .insert_source(receive, move |event, _, ui| {
            if let Event::Msg(message) = event {
                hear(ui, message);
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(send)
}

/// The program's loop: it sleeps until something happens, and ends with the
/// program.
pub fn run<U: Wired>(
    ui: &mut U,
    mut queue: EventQueue<U>,
    event_loop: &mut EventLoop<'static, U>,
) -> Result<(), String> {
    // Whether the compositor blurs is known before the first picture.
    queue.roundtrip(ui).map_err(|e| e.to_string())?;
    let (conn, handle) = (ui.parts().wl.conn.clone(), ui.parts().handle.clone());
    WaylandSource::new(conn, queue)
        .insert(handle)
        .map_err(|e| e.to_string())?;
    while ui.running() {
        event_loop
            .dispatch(None, ui)
            .map_err(|e| format!("event loop: {e}"))?;
    }
    Ok(())
}
