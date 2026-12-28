//! Wayland events besides input and the copies: globals, outputs, layer
//! surfaces, frame callbacks and the clipboard.

use std::io::Write;
use std::sync::Arc;

use niwoe_screenshot::upright::Turn;
use wayland_client::protocol::{
    wl_buffer, wl_callback, wl_compositor, wl_output, wl_registry, wl_seat, wl_shm, wl_shm_pool,
    wl_surface,
};
use wayland_client::{
    delegate_noop, event_created_child, Connection, Dispatch, QueueHandle, WEnum,
};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::{
    ext_foreign_toplevel_handle_v1, ext_foreign_toplevel_list_v1,
};
use wayland_protocols::wp::cursor_shape::v1::client::{
    wp_cursor_shape_device_v1, wp_cursor_shape_manager_v1,
};
use wayland_protocols::wp::viewporter::client::{wp_viewport, wp_viewporter};
use wayland_protocols_wlr::data_control::v1::client::{
    zwlr_data_control_device_v1, zwlr_data_control_manager_v1, zwlr_data_control_offer_v1,
    zwlr_data_control_source_v1,
};
use wayland_protocols_wlr::layer_shell::v1::client::{zwlr_layer_shell_v1, zwlr_layer_surface_v1};
use wayland_protocols_wlr::screencopy::v1::client::zwlr_screencopy_manager_v1;

use super::{App, Screen};

impl Dispatch<wl_registry::WlRegistry, ()> for App {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match event {
            wl_registry::Event::Global {
                name,
                interface,
                version,
            } => match interface.as_str() {
                "wl_compositor" => {
                    state.compositor = Some(registry.bind(name, version.min(4), qh, ()))
                }
                "wl_shm" => state.shm = Some(registry.bind(name, 1, qh, ())),
                "wl_seat" => state.seat = Some(registry.bind(name, version.min(7), qh, ())),
                "zwlr_layer_shell_v1" => {
                    state.layer_shell = Some(registry.bind(name, version.min(4), qh, ()));
                }
                "zwlr_screencopy_manager_v1" => {
                    state.screencopy = Some(registry.bind(name, version.min(3), qh, ()));
                }
                "zwlr_data_control_manager_v1" => {
                    state.data_control = Some(registry.bind(name, 1, qh, ()));
                }
                "ext_foreign_toplevel_list_v1" if state.share => {
                    registry.bind::<ext_foreign_toplevel_list_v1::ExtForeignToplevelListV1, _, _>(
                        name,
                        1,
                        qh,
                        (),
                    );
                }
                "wp_viewporter" => state.viewporter = Some(registry.bind(name, 1, qh, ())),
                "wp_cursor_shape_manager_v1" => {
                    state.cursor_shapes = Some(registry.bind(name, 1, qh, ()));
                }
                // Version 4 tells the connector's name ("DP-1").
                "wl_output" if version >= 4 => {
                    let output = registry.bind(name, 4, qh, name);
                    state.screens.push(Screen::new(name, output));
                }
                _ => {}
            },
            wl_registry::Event::GlobalRemove { name } => {
                if let Some(i) = state.screens.iter().position(|s| s.name == name) {
                    tracing::info!(output = name, "output gone; the tool closes");
                    state.screens[i].hide();
                    state.outcome = Some(niwoe_ctl::screenshot::Outcome::Cancelled);
                    state.finished = true;
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<ext_foreign_toplevel_list_v1::ExtForeignToplevelListV1, ()> for App {
    fn event(
        _: &mut Self,
        _: &ext_foreign_toplevel_list_v1::ExtForeignToplevelListV1,
        _: ext_foreign_toplevel_list_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }

    event_created_child!(App, ext_foreign_toplevel_list_v1::ExtForeignToplevelListV1, [
        ext_foreign_toplevel_list_v1::EVT_TOPLEVEL_OPCODE => (ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1, ()),
    ]);
}

impl Dispatch<ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1, ()> for App {
    fn event(
        state: &mut Self,
        _: &ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1,
        event: ext_foreign_toplevel_handle_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let ext_foreign_toplevel_handle_v1::Event::Identifier { identifier } = event {
            state.shared_names.push(identifier);
        }
    }
}

impl Dispatch<wl_output::WlOutput, u32> for App {
    fn event(
        state: &mut Self,
        _: &wl_output::WlOutput,
        event: wl_output::Event,
        name: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(screen) = state.screens.iter_mut().find(|s| s.name == *name) else {
            return;
        };
        match event {
            wl_output::Event::Name { name } => screen.connector = name,
            wl_output::Event::Geometry { transform, .. } => {
                screen.turn = Turn::from_output(transform.into());
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for App {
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
        if caps.contains(wl_seat::Capability::Keyboard) && state.wl_keyboard.is_none() {
            state.wl_keyboard = Some(seat.get_keyboard(qh, ()));
        }
        if caps.contains(wl_seat::Capability::Pointer) && state.wl_pointer.is_none() {
            let pointer = seat.get_pointer(qh, ());
            state.cursor_device = state
                .cursor_shapes
                .as_ref()
                .map(|shapes| shapes.get_pointer(&pointer, qh, ()));
            state.wl_pointer = Some(pointer);
        }
    }
}

impl Dispatch<zwlr_layer_surface_v1::ZwlrLayerSurfaceV1, u32> for App {
    fn event(
        state: &mut Self,
        layer: &zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        name: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwlr_layer_surface_v1::Event::Configure { serial, .. } => {
                layer.ack_configure(serial);
                if let Some(screen) = state.screens.iter_mut().find(|s| s.name == *name) {
                    screen.configured = true;
                    screen.needs_render = true;
                }
            }
            zwlr_layer_surface_v1::Event::Closed => {
                state.outcome = Some(niwoe_ctl::screenshot::Outcome::Cancelled);
                state.finished = true;
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_callback::WlCallback, u32> for App {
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
            }
        }
    }
}

impl Dispatch<zwlr_data_control_source_v1::ZwlrDataControlSourceV1, ()> for App {
    fn event(
        state: &mut Self,
        source: &zwlr_data_control_source_v1::ZwlrDataControlSourceV1,
        event: zwlr_data_control_source_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwlr_data_control_source_v1::Event::Send { mime_type, fd } => {
                let Some(clip) = &state.clip else { return };
                if mime_type != PNG {
                    return;
                }
                // A reader may be slow; the event loop must not wait for it.
                let png = Arc::clone(&clip.png);
                let spawned =
                    std::thread::Builder::new()
                        .name("clipboard".into())
                        .spawn(move || {
                            let mut file = std::fs::File::from(fd);
                            if let Err(error) = file.write_all(&png) {
                                tracing::warn!("clipboard: {error}");
                            }
                        });
                if let Err(error) = spawned {
                    tracing::warn!("no clipboard thread: {error}");
                }
            }
            zwlr_data_control_source_v1::Event::Cancelled => {
                // Something else is in the clipboard now: done.
                source.destroy();
                state.clip = None;
            }
            _ => {}
        }
    }
}

/// The type the picture is offered as.
pub const PNG: &str = "image/png";

impl Dispatch<zwlr_data_control_device_v1::ZwlrDataControlDeviceV1, ()> for App {
    fn event(
        _: &mut Self,
        device: &zwlr_data_control_device_v1::ZwlrDataControlDeviceV1,
        event: zwlr_data_control_device_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use zwlr_data_control_device_v1::Event;
        // Other programs' offers are never read; the few that come while
        // the picture is offered end with the process.
        if let Event::Finished = event {
            device.destroy();
        }
    }

    event_created_child!(App, zwlr_data_control_device_v1::ZwlrDataControlDeviceV1, [
        zwlr_data_control_device_v1::EVT_DATA_OFFER_OPCODE => (zwlr_data_control_offer_v1::ZwlrDataControlOfferV1, ()),
    ]);
}

delegate_noop!(App: ignore wl_compositor::WlCompositor);
delegate_noop!(App: ignore wl_surface::WlSurface);
delegate_noop!(App: ignore wl_shm::WlShm);
delegate_noop!(App: ignore wl_shm_pool::WlShmPool);
delegate_noop!(App: ignore wl_buffer::WlBuffer);
delegate_noop!(App: ignore zwlr_layer_shell_v1::ZwlrLayerShellV1);
delegate_noop!(App: ignore zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1);
delegate_noop!(App: ignore zwlr_data_control_manager_v1::ZwlrDataControlManagerV1);
delegate_noop!(App: ignore zwlr_data_control_offer_v1::ZwlrDataControlOfferV1);
delegate_noop!(App: ignore wp_viewporter::WpViewporter);
delegate_noop!(App: ignore wp_viewport::WpViewport);
delegate_noop!(App: ignore wp_cursor_shape_manager_v1::WpCursorShapeManagerV1);
delegate_noop!(App: ignore wp_cursor_shape_device_v1::WpCursorShapeDeviceV1);
