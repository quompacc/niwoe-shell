//! Keyboard and pointer: the devices, which surface has focus, where the pointer is.

use crate::wayland::SurfaceKind;
use wayland_client::protocol::{wl_keyboard, wl_pointer};

pub(crate) struct SeatInput {
    pub(crate) keyboard: Option<wl_keyboard::WlKeyboard>,
    pub(crate) keyboard_focus: SurfaceKind,
    pub(crate) pointer: Option<wl_pointer::WlPointer>,
    pub(crate) pointer_position: (f64, f64),
    pub(crate) pointer_surface: SurfaceKind,
}
