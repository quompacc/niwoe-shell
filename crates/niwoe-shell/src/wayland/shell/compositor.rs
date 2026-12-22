//! niri's workspaces and windows: its model and what the bar derives from it.

use crate::wayland::types::{OutputView, OutputWorkspaceState, WindowInfo};

pub(crate) struct CompositorView {
    pub(crate) focused_window_id: Option<String>,
    /// niri's workspaces and windows from its event stream.
    pub(crate) model: niwoe_niri::Model,
    pub(crate) focused_title: Option<String>,
    pub(crate) windows: Vec<WindowInfo>,
    /// The workspaces of every monitor, for its bar.
    pub(crate) views: Vec<OutputView>,
    /// The monitor niri has focused. The fields below and the workspace
    /// popup's entries are its view.
    pub(crate) focused_output: Option<String>,
    /// A click on a bar just moved there: the window niri focuses next is
    /// that monitor's own, not a move on from what the click opened.
    pub(crate) switched_by_click: bool,
    pub(crate) active_workspace: u8,
    pub(crate) focused_output_id: Option<u32>,
    pub(crate) output_workspaces: Vec<OutputWorkspaceState>,
    pub(crate) output_workspace_state_available: bool,
    pub(crate) workspace_window_counts: [u16; niwoe_config::MAX_WORKSPACES],
    pub(crate) occupied_workspaces: [bool; niwoe_config::MAX_WORKSPACES],
    pub(crate) occupied_state_available: bool,
    pub(crate) workspace_state_received: bool,
    pub(crate) workspace_indicator_dirty: bool,
    pub(crate) occupied_unavailable_logged: bool,
}

impl CompositorView {
    /// The workspaces of the monitor `output`; none before niri reports.
    pub(crate) fn view(&self, output: &str) -> &OutputView {
        static NONE: OutputView = OutputView::NONE;
        self.views
            .iter()
            .find(|view| view.output == output)
            .unwrap_or(&NONE)
    }
}
