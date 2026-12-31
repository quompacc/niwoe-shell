//! The mouse of a surface with one button (the lock, the password question):
//! where it is and whether the left button went down.

use wayland_client::protocol::{wl_pointer, wl_seat, wl_surface};
use wayland_client::{Dispatch, Proxy, QueueHandle, WEnum};
use wayland_protocols::wp::cursor_shape::v1::client::{
    wp_cursor_shape_device_v1::{Shape, WpCursorShapeDeviceV1},
    wp_cursor_shape_manager_v1::WpCursorShapeManagerV1,
};

/// `BTN_LEFT` of the kernel's input codes.
const BTN_LEFT: u32 = 0x110;

/// The mouse and where it is, in the surface's own pixels.
#[derive(Default)]
pub struct Mouse {
    pub shapes: Option<WpCursorShapeManagerV1>,
    device: Option<wl_pointer::WlPointer>,
    shape: Option<WpCursorShapeDeviceV1>,
    pub at: Option<(wl_surface::WlSurface, f64, f64)>,
}

impl Mouse {
    /// Comes again whenever any device is added or removed.
    pub fn capability<S>(&mut self, seat: &wl_seat::WlSeat, there: bool, qh: &QueueHandle<S>)
    where
        S: Dispatch<wl_pointer::WlPointer, ()> + Dispatch<WpCursorShapeDeviceV1, ()> + 'static,
    {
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

    /// Follow `event`; whether it is a press of the left button.
    pub fn pressed(&mut self, event: wl_pointer::Event) -> bool {
        match event {
            wl_pointer::Event::Enter {
                serial,
                surface,
                surface_x,
                surface_y,
            } => {
                if let Some(shape) = &self.shape {
                    shape.set_shape(serial, Shape::Default);
                }
                self.at = Some((surface, surface_x, surface_y));
            }
            wl_pointer::Event::Leave { .. } => self.at = None,
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => {
                if let Some((_, x, y)) = &mut self.at {
                    (*x, *y) = (surface_x, surface_y);
                }
            }
            wl_pointer::Event::Button { button, state, .. } => {
                let down = WEnum::Value(wl_pointer::ButtonState::Pressed);
                return button == BTN_LEFT && state == down;
            }
            _ => {}
        }
        false
    }
}
