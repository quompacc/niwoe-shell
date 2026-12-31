// The mouse on the dialog: the arrow in the field does what Enter does.

use niwoe_sys::mouse::Mouse;

/// Whether the mouse is over the arrow.
fn on_arrow(state: &AppState) -> bool {
    let (Some((surface, x, y)), Some(popup), Some(active)) =
        (&state.mouse.at, &state.popup, &state.active)
    else {
        return false;
    };
    let zoom = f64::from(popup.zoom.percent()) / 100.0;
    let button = niwoe_scene::pill_button(ui::field(active.message.len()));
    &popup.surface == surface && niwoe_scene::on_button(button, x / zoom, y / zoom)
}

impl Dispatch<wl_pointer::WlPointer, ()> for AppState {
    fn event(
        state: &mut Self,
        _: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if state.mouse.pressed(event) && on_arrow(state) && state.submit(qh) {
            state.draw(qh);
        }
    }
}

delegate_noop!(AppState: ignore wp_cursor_shape_manager_v1::WpCursorShapeManagerV1);
delegate_noop!(AppState: ignore wp_cursor_shape_device_v1::WpCursorShapeDeviceV1);
