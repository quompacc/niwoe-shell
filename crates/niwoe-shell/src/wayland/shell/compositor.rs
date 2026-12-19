//! niri's workspaces and windows: its model and what the bar derives from it.

use crate::wayland::types::{OutputWorkspaceState, WindowInfo};

pub(crate) struct CompositorView {
    pub(crate) focused_window_id: Option<String>,
    /// niri's workspaces and windows from its event stream.
    pub(crate) model: niwoe_niri::Model,
    pub(crate) focused_title: Option<String>,
    pub(crate) windows: Vec<WindowInfo>,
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
