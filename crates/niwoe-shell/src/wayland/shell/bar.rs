//! What every bar shares; each monitor has its own surface and hover
//! (`screens.rs`).

use crate::panel::PinnedApp;

pub(crate) struct BarUi {
    pub(crate) pinned_apps: Vec<PinnedApp>,
    /// The status menu was opened from the session button, which then
    /// shows it as open instead of the status button.
    pub(crate) status_menu_from_session: bool,
    pub(crate) last_clock: String,
    pub(crate) pointer: crate::wayland::state::task_pointer::TaskPointer,
}
