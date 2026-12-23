//! What every bar shares; each monitor has its own surface and hover
//! (`screens.rs`).

use crate::panel::PinnedApp;

pub(crate) struct BarUi {
    pub(crate) pinned_apps: Vec<PinnedApp>,
    /// The shared menu shows the session (power button), not the status.
    pub(crate) session_menu: bool,
    pub(crate) last_clock: String,
    pub(crate) pointer: crate::wayland::state::task_pointer::TaskPointer,
}
