//! The bar: its model, pinned apps, hover and what it last drew.

use super::PanelRenderSignature;
use crate::panel::{self, PinnedApp};

pub(crate) struct BarUi {
    pub(crate) state: panel::PanelState,
    pub(crate) pinned_apps: Vec<PinnedApp>,
    pub(crate) widget_state: Option<(niwoe_ui::WidgetPath, niwoe_ui::WidgetState)>,
    /// The status menu was opened from the session button, which then
    /// shows it as open instead of the status button.
    pub(crate) status_menu_from_session: bool,
    /// What the bar last showed as open, to redraw it when that changes.
    pub(crate) drawn_open: crate::panel_view::OpenButtons,
    pub(crate) last_signature: Option<PanelRenderSignature>,
    pub(crate) last_clock: String,
}
