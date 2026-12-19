//! The workspace popup of the bar.

use crate::workspaces::WorkspacePopupState;

pub(crate) struct WorkspacePopup {
    pub(crate) state: WorkspacePopupState,
    pub(crate) hover_idx: Option<usize>,
    pub(crate) dirty: bool,
    pub(crate) open: bool,
}
