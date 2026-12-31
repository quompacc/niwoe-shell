// The mouse on the lock: the arrow in the field does what Enter does.

use niwoe_sys::mouse::Mouse;

/// Whether the mouse is over the arrow.
fn on_arrow(state: &AppState) -> bool {
    let Some((surface, x, y)) = &state.mouse.at else {
        return false;
    };
    let mut all = state.lock_surfaces.iter();
    all.find(|ls| &ls.surface == surface).is_some_and(|ls| {
        let zoom = f64::from(ls.zoom.percent()) / 100.0;
        let button = scene::Layout::new(ls.width, ls.height).button();
        niwoe_scene::on_button(button, x / zoom, y / zoom)
    })
}

impl Dispatch<wl_pointer::WlPointer, ()> for AppState {
    fn event(
        state: &mut Self,
        _: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if state.mouse.pressed(event) && on_arrow(state) {
            submit(state);
        }
    }
}

delegate_noop!(AppState: ignore wp_cursor_shape_manager_v1::WpCursorShapeManagerV1);
delegate_noop!(AppState: ignore wp_cursor_shape_device_v1::WpCursorShapeDeviceV1);
