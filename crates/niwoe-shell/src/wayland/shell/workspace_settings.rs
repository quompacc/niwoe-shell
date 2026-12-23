//! The named workspaces and the "Arbeitsbereiche" settings page.

pub(crate) struct WorkspaceSettings {
    /// The named workspaces of the "Arbeitsbereiche" page.
    pub(crate) config: Vec<niwoe_config::WorkspaceConfig>,
    /// The last move sent to put the named workspaces in order.
    pub(crate) reorder_sent: Option<(String, u8)>,
    /// "Arbeitsbereiche" page: open workspace, typed name, and whether the
    /// page asks if the open one is to go.
    pub(crate) open: Option<usize>,
    pub(crate) rename: Option<String>,
    pub(crate) deleting: bool,
}
