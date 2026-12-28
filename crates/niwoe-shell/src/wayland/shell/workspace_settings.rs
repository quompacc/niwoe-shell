//! The named workspaces and the "Arbeitsflächen" settings page.

pub(crate) struct WorkspaceSettings {
    /// The named workspaces of the "Arbeitsflächen" page.
    pub(crate) config: Vec<niwoe_config::WorkspaceConfig>,
    /// Still to be pinned: the programs of the taskbar up to 0.27.
    pub(crate) bound: Option<niwoe_config::BoundPrograms>,
    /// The last move sent to put the named workspaces in order.
    pub(crate) reorder_sent: Option<(String, u8)>,
    /// "Arbeitsflächen" page: open workspace, typed name, and whether the
    /// page asks if the open one is to go.
    pub(crate) open: Option<usize>,
    pub(crate) rename: Option<String>,
    pub(crate) deleting: bool,
}
