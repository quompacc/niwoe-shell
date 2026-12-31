// The mouse on the dialog: the arrow in the field does what Enter does.

/// `BTN_LEFT` of the kernel's input codes.
const BTN_LEFT: u32 = 0x110;

/// The mouse and where it is, in the surface's own pixels.
#[derive(Default)]
struct Mouse {
    shapes: Option<wp_cursor_shape_manager_v1::WpCursorShapeManagerV1>,
    device: Option<wl_pointer::WlPointer>,
    shape: Option<wp_cursor_shape_device_v1::WpCursorShapeDeviceV1>,
    at: Option<(wl_surface::WlSurface, f64, f64)>,
}

impl Mouse {
    /// Comes again whenever any device is added or removed.
    fn capability(&mut self, seat: &wl_seat::WlSeat, there: bool, qh: &QueueHandle<AppState>) {
        if there && self.device.is_none() {
            let device = seat.get_pointer(qh, ());
            self.shape = self.shapes.as_ref().map(|s| s.get_pointer(&device, qh, ()));
            self.device = Some(device);
        } else if !there {
            self.at = None;
            if let Some(shape) = self.shape.take() {
                shape.destroy();
            }
            if let Some(device) = self.device.take() {
                if device.version() >= 3 {
                    device.release();
                }
            }
        }
    }
}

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
        match event {
            wl_pointer::Event::Enter {
                serial,
                surface,
                surface_x,
                surface_y,
            } => {
                if let Some(shape) = &state.mouse.shape {
                    shape.set_shape(serial, wp_cursor_shape_device_v1::Shape::Default);
                }
                state.mouse.at = Some((surface, surface_x, surface_y));
            }
            wl_pointer::Event::Leave { .. } => state.mouse.at = None,
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => {
                if let Some((_, x, y)) = &mut state.mouse.at {
                    (*x, *y) = (surface_x, surface_y);
                }
            }
            wl_pointer::Event::Button {
                button: BTN_LEFT,
                state: WEnum::Value(wl_pointer::ButtonState::Pressed),
                ..
            } if on_arrow(state) && state.submit(qh) => state.draw(qh),
            _ => {}
        }
    }
}

delegate_noop!(AppState: ignore wp_cursor_shape_manager_v1::WpCursorShapeManagerV1);
delegate_noop!(AppState: ignore wp_cursor_shape_device_v1::WpCursorShapeDeviceV1);
