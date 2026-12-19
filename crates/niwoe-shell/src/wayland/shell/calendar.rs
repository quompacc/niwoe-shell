//! The calendar popup: open, needs a redraw, how it shows the date.

use crate::wayland::calendar::CalendarDisplayPolicy;

pub(crate) struct CalendarPopup {
    pub(crate) dirty: bool,
    pub(crate) open: bool,
    pub(crate) display_policy: CalendarDisplayPolicy,
}
