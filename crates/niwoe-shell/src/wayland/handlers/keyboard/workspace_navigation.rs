use super::*;

impl NiwoeShell {
    pub(super) fn workspace_navigation_key(&mut self, qh: &QueueHandle<Self>, key: Keysym) {
        let page = crate::workspaces::page_size() as isize;
        let columns = niwoe_tokens::WorkspaceSwitcher::DEFAULT.columns as isize;
        match key {
            Keysym::Escape => {
                self.close_workspace_popup(CommitReason::Input);
            }
            Keysym::Return | Keysym::KP_Enter => {
                if let Some(entry) = self
                    .workspace_popup
                    .state
                    .entries
                    .get(self.workspace_popup.state.selected)
                {
                    let workspace = entry.workspace;
                    self.handle_workspace_click(qh, crate::ClickAction::SwitchWorkspace(workspace));
                }
                return;
            }
            Keysym::Left | Keysym::ISO_Left_Tab => self.workspace_popup.state.select_relative(-1),
            Keysym::Right | Keysym::Tab => self.workspace_popup.state.select_relative(1),
            Keysym::Up => self.workspace_popup.state.select_relative(-columns),
            Keysym::Down => self.workspace_popup.state.select_relative(columns),
            Keysym::Page_Up => self.workspace_popup.state.select_relative(-page),
            Keysym::Page_Down => self.workspace_popup.state.select_relative(page),
            Keysym::Home => self.workspace_popup.state.selected = 0,
            Keysym::End => {
                self.workspace_popup.state.selected =
                    self.workspace_popup.state.entries.len().saturating_sub(1)
            }
            _ => return,
        }
        self.workspace_popup.hover_idx = None;
        self.draw_workspace_popup(qh, RepaintReason::Keyboard);
    }
}
