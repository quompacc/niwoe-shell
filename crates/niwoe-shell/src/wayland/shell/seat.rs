//! Keyboard and pointer: the devices, which surface has focus, where the pointer is.

use crate::wayland::SurfaceKind;
use wayland_client::protocol::{wl_keyboard, wl_pointer};

pub(crate) struct SeatInput {
    pub(crate) keyboard: Option<wl_keyboard::WlKeyboard>,
    pub(crate) keyboard_focus: SurfaceKind,
    /// Ctrl is held (without Alt).
    pub(crate) ctrl: bool,
    pub(crate) pointer: Option<wl_pointer::WlPointer>,
    pub(crate) pointer_position: (f64, f64),
    /// The monitor of the surface a pointer event being handled is on.
    pub(crate) pointer_output: Option<wayland_client::protocol::wl_output::WlOutput>,
    pub(crate) pointer_surface: SurfaceKind,
}
