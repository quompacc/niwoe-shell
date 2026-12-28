//! Wayland events: globals, outputs, keyboard, pointer, layer surfaces and
//! frame callbacks.

use wayland_client::protocol::{
    wl_buffer, wl_callback, wl_compositor, wl_keyboard, wl_output, wl_pointer, wl_registry,
    wl_seat, wl_shm, wl_shm_pool, wl_surface,
};
use wayland_client::{delegate_noop, Connection, Dispatch, QueueHandle, WEnum};
use wayland_protocols::wp::cursor_shape::v1::client::{
    wp_cursor_shape_device_v1, wp_cursor_shape_manager_v1,
};
use wayland_protocols_wlr::layer_shell::v1::client::{zwlr_layer_shell_v1, zwlr_layer_surface_v1};
use xkbcommon::xkb;

use super::AppState;
use crate::control;
use crate::view::Key;
use niwoe_scene::{keymap, layout_name};
use niwoe_sys::hidpi::ScaleHandler;

/// Linux's code of the left mouse button.
const BTN_LEFT: u32 = 0x110;

impl Dispatch<wl_registry::WlRegistry, ()> for AppState {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match event {
            wl_registry::Event::GlobalRemove { name } => state.remove_output(name),
            wl_registry::Event::Global {
                name,
                interface,
                version,
            } => match interface.as_str() {
                "wl_compositor" => {
                    state.compositor = Some(registry.bind(name, version.min(5), qh, ()));
                }
                "wl_shm" => state.shm = Some(registry.bind(name, 1, qh, ())),
                "wl_seat" => state.seat = Some(registry.bind(name, version.min(7), qh, ())),
                "zwlr_layer_shell_v1" => {
                    state.layer_shell = Some(registry.bind(name, version.min(4), qh, ()));
                }
                "wp_cursor_shape_manager_v1" => {
                    state.cursor_shapes = Some(registry.bind(name, 1, qh, ()));
                }
                "wl_output" => {
                    let output = registry.bind(name, version.min(3), qh, ());
                    state.add_screen(name, output, qh);
                }
                other => state.scales.global(registry, name, other, qh),
            },
            _ => {}
        }
    }
}

impl ScaleHandler for AppState {
    fn surface_scale_changed(&mut self, _: &QueueHandle<Self>, surface: &wl_surface::WlSurface) {
        if let Some(screen) = self.screens.iter_mut().find(|s| s.surface == *surface) {
            screen.needs_render = true;
        }
    }
}

niwoe_sys::delegate_hidpi!(AppState);

impl Dispatch<wl_seat::WlSeat, ()> for AppState {
    fn event(
        state: &mut Self,
        seat: &wl_seat::WlSeat,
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
        if caps.contains(wl_seat::Capability::Keyboard) {
            seat.get_keyboard(qh, ());
        }
        if caps.contains(wl_seat::Capability::Pointer) && state.pointer.is_none() {
            let pointer = seat.get_pointer(qh, ());
            state.cursor_device = state
                .cursor_shapes
                .as_ref()
                .map(|shapes| shapes.get_pointer(&pointer, qh, ()));
            state.pointer = Some(pointer);
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for AppState {
    fn event(
        state: &mut Self,
        _: &wl_keyboard::WlKeyboard,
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
            } => {
                if let Some(keymap) = keymap::from_fd(&state.xkb_ctx, &fd, size) {
                    state.layout = layout_name::localized(keymap.layout_get_name(0));
                    state.xkb_state = Some(xkb::State::new(&keymap));
                    state.content_changed();
                }
            }
            wl_keyboard::Event::Modifiers {
                mods_depressed,
                mods_latched,
                mods_locked,
                group,
                ..
            } => {
                let Some(xkb_state) = state.xkb_state.as_mut() else {
                    return;
                };
                xkb_state.update_mask(mods_depressed, mods_latched, mods_locked, 0, 0, group);
                let caps =
                    xkb_state.mod_name_is_active(xkb::MOD_NAME_CAPS, xkb::STATE_MODS_EFFECTIVE);
                let layout = layout_name::localized(xkb_state.get_keymap().layout_get_name(group));
                if caps != state.view.caps_lock || layout != state.layout {
                    state.view.caps_lock = caps;
                    state.layout = layout;
                    state.content_changed();
                }
            }
            wl_keyboard::Event::Key {
                key,
                state: WEnum::Value(wl_keyboard::KeyState::Pressed),
                ..
            } => {
                let Some(xkb_state) = state.xkb_state.as_ref() else {
                    return;
                };
                // A shortcut (Super+T, Ctrl+Alt+Del, …) is no input.
                if keymap::is_shortcut(xkb_state) {
                    return;
                }
                let code = xkb::Keycode::new(key + 8);
                use xkb::keysyms;
                let key = match xkb_state.key_get_one_sym(code).raw() {
                    keysyms::KEY_Return | keysyms::KEY_KP_Enter => Key::Enter,
                    keysyms::KEY_BackSpace => Key::Backspace,
                    keysyms::KEY_Escape => Key::Escape,
                    keysyms::KEY_Up => Key::Up,
                    keysyms::KEY_Down => Key::Down,
                    keysyms::KEY_Left | keysyms::KEY_Right => Key::Sideways,
                    _ => {
                        // One key may type more than one character
                        // (compose); each goes in on its own.
                        for ch in xkb_state.key_get_utf8(code).chars() {
                            control::key(state, Key::Char(ch));
                        }
                        return;
                    }
                };
                control::key(state, key);
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_pointer::WlPointer, ()> for AppState {
    fn event(
        state: &mut Self,
        pointer: &wl_pointer::WlPointer,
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
                match (&state.cursor_device, state.cursor_moved) {
                    (Some(device), true) => {
                        device.set_shape(serial, wp_cursor_shape_device_v1::Shape::Default);
                    }
                    // At the start the pointer rests in the middle of the
                    // screen, on the wordmark: hidden until it moves.
                    (Some(_), false) => {
                        pointer.set_cursor(serial, None, 0, 0);
                        state.cursor_hidden = Some(serial);
                    }
                    (None, _) => {}
                }
                state.pointer_on = Some(surface);
                control::pointer_moved(state, Some((surface_x, surface_y)));
            }
            wl_pointer::Event::Leave { .. } => {
                state.cursor_hidden = None;
                state.pointer_on = None;
                control::pointer_moved(state, None);
            }
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => {
                state.cursor_moved = true;
                if let (Some(serial), Some(device)) =
                    (state.cursor_hidden.take(), &state.cursor_device)
                {
                    device.set_shape(serial, wp_cursor_shape_device_v1::Shape::Default);
                }
                control::pointer_moved(state, Some((surface_x, surface_y)));
            }
            wl_pointer::Event::Button {
                button: BTN_LEFT,
                state: WEnum::Value(wl_pointer::ButtonState::Pressed),
                ..
            } => control::click(state),
            _ => {}
        }
    }
}

impl Dispatch<zwlr_layer_surface_v1::ZwlrLayerSurfaceV1, u32> for AppState {
    fn event(
        state: &mut Self,
        layer: &zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        name: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwlr_layer_surface_v1::Event::Configure {
                serial,
                width,
                height,
            } => {
                layer.ack_configure(serial);
                let Some(screen) = state.screens.iter_mut().find(|s| s.name == *name) else {
                    return;
                };
                let (w, h) = (width.max(1), height.max(1));
                if (screen.width, screen.height) != (w, h) {
                    tracing::info!(
                        output = name,
                        width = w,
                        height = h,
                        "login surface configured"
                    );
                    screen.shm = None;
                    if let Some(buffer) = screen.buffer.take() {
                        buffer.destroy();
                    }
                    screen.width = w;
                    screen.height = h;
                }
                screen.configured = true;
                screen.needs_render = true;
            }
            zwlr_layer_surface_v1::Event::Closed => {
                // The compositor took the surface away (its output went).
                state.remove_output(*name);
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_callback::WlCallback, u32> for AppState {
    fn event(
        state: &mut Self,
        _: &wl_callback::WlCallback,
        event: wl_callback::Event,
        name: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_callback::Event::Done { .. } = event {
            if let Some(screen) = state.screens.iter_mut().find(|s| s.name == *name) {
                screen.frame_pending = false;
                screen.needs_render = true;
            }
        }
    }
}

delegate_noop!(AppState: ignore wl_compositor::WlCompositor);
delegate_noop!(AppState: ignore wl_surface::WlSurface);
delegate_noop!(AppState: ignore wl_shm::WlShm);
delegate_noop!(AppState: ignore wl_shm_pool::WlShmPool);
delegate_noop!(AppState: ignore wl_buffer::WlBuffer);
delegate_noop!(AppState: ignore wl_output::WlOutput);
delegate_noop!(AppState: ignore zwlr_layer_shell_v1::ZwlrLayerShellV1);
delegate_noop!(AppState: ignore wp_cursor_shape_manager_v1::WpCursorShapeManagerV1);
delegate_noop!(AppState: ignore wp_cursor_shape_device_v1::WpCursorShapeDeviceV1);
