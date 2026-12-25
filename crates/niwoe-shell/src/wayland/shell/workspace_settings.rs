//! The named workspaces and the "Arbeitsflächen" settings page.

pub(crate) struct WorkspaceSettings {
    /// The named workspaces of the "Arbeitsflächen" page.
    pub(crate) config: Vec<niwoe_config::WorkspaceConfig>,
    /// How the taskbar shows and treats them.
    pub(crate) bar: niwoe_config::WorkspaceBar,
    /// Programs just given to a workspace; their windows follow once niri
    /// has it.
    pub(crate) gather: Vec<niwoe_config::WorkspaceApp>,
    /// Programs the shell started whose first window is still to come.
    pub(crate) started: Vec<crate::workspace_bar::Started>,
    /// The last move sent to put the named workspaces in order.
    pub(crate) reorder_sent: Option<(String, u8)>,
    /// "Arbeitsflächen" page: open workspace, typed name, and whether the
    /// page asks if the open one is to go.
    pub(crate) open: Option<usize>,
    pub(crate) rename: Option<String>,
    pub(crate) deleting: bool,
}
