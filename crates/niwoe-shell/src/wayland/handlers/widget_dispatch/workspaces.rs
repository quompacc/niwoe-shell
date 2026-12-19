impl NiwoeShell {
    fn dispatch_workspace_action(
        &mut self,
        qh: &QueueHandle<Self>,
        action: crate::workspace_settings::PageAction,
    ) {
        use crate::workspace_settings::{self as ws, PageAction};
        let open = self.settings_workspace_open;
        let changed = match (action, open) {
            (PageAction::Add, _) => {
                let added = ws::add(&mut self.workspace_config);
                if added {
                    self.settings_workspace_open = Some(self.workspace_config.len() - 1);
                    self.settings_workspace_page = 0;
                }
                added
            }
            (PageAction::Open(index), _) => {
                if index < self.workspace_config.len() {
                    self.settings_workspace_open = Some(index);
                    self.settings_workspace_page = 0;
                }
                false
            }
            (PageAction::Back, _) => {
                self.close_workspace_details();
                false
            }
            (PageAction::Rename, Some(index)) => {
                self.settings_workspace_rename = self
                    .workspace_config
                    .get(index)
                    .map(|workspace| workspace.name.clone());
                false
            }
            (PageAction::MoveUp, Some(index)) => {
                let moved = ws::move_up(&mut self.workspace_config, index);
                if moved {
                    self.settings_workspace_open = Some(index - 1);
                }
                moved
            }
            (PageAction::Delete, Some(index)) => {
                let removed = ws::remove(&mut self.workspace_config, index);
                self.close_workspace_details();
                removed
            }
            (PageAction::Unassign(app), Some(index)) => {
                ws::unassign(&mut self.workspace_config, index, app)
            }
            (PageAction::Assign(n), Some(index)) => {
                let app = ws::candidates(&self.workspace_config, index, &self.launcher_state.apps)
                    .get(n)
                    .map(|app| (*app).clone());
                app.is_some_and(|app| ws::assign(&mut self.workspace_config, index, &app))
            }
            (PageAction::Page { forward }, Some(index)) => {
                self.page_workspace_programs(index, forward);
                false
            }
            _ => false,
        };
        if changed {
            self.save_workspaces(qh);
        }
        self.draw_launcher(qh, RepaintReason::Pointer);
    }

    pub(crate) fn close_workspace_details(&mut self) {
        self.settings_workspace_open = None;
        self.settings_workspace_page = 0;
        self.settings_workspace_rename = None;
    }

    fn page_workspace_programs(&mut self, index: usize, forward: bool) {
        let count = crate::workspace_settings::candidates(
            &self.workspace_config,
            index,
            &self.launcher_state.apps,
        )
        .len();
        let assigned = self.workspace_config.get(index).map_or(0, |w| w.apps.len());
        let (_, height) = self.launcher_content_size();
        let content_height = crate::settings_view::page_body_height(height);
        let slots = crate::settings_view::workspace_page_slots(content_height, assigned);
        let pages = count.div_ceil(slots).max(1);
        self.settings_workspace_page = if forward {
            self.settings_workspace_page.saturating_add(1).min(pages - 1)
        } else {
            self.settings_workspace_page.saturating_sub(1)
        };
    }

    /// Take the typed name: niri renames the workspace first, so its
    /// windows stay on it, then the files follow.
    pub(crate) fn commit_workspace_rename(&mut self, qh: &QueueHandle<Self>) {
        let (Some(index), Some(typed)) = (
            self.settings_workspace_open,
            self.settings_workspace_rename.take(),
        ) else {
            return;
        };
        let old = self.workspace_config.get(index).map(|w| w.name.clone());
        if let Some(old) = old {
            if crate::workspace_settings::rename(&mut self.workspace_config, index, &typed) {
                let new = self.workspace_config[index].name.clone();
                self.niri_rename_workspace(&old, &new);
                self.save_workspaces(qh);
            }
        }
        self.draw_launcher(qh, RepaintReason::Keyboard);
    }

    /// A key while a new name is typed: Enter takes it, Esc drops it.
    pub(crate) fn workspace_rename_key(
        &mut self,
        qh: &QueueHandle<Self>,
        keysym: smithay_client_toolkit::seat::keyboard::Keysym,
    ) {
        use smithay_client_toolkit::seat::keyboard::Keysym;
        match keysym {
            Keysym::Return | Keysym::KP_Enter => {
                self.commit_workspace_rename(qh);
                return;
            }
            Keysym::Escape => self.settings_workspace_rename = None,
            Keysym::BackSpace => {
                if let Some(name) = self.settings_workspace_rename.as_mut() {
                    name.pop();
                }
            }
            _ => {
                if let (Some(name), Some(ch)) = (
                    self.settings_workspace_rename.as_mut(),
                    keysym.key_char().filter(|c| !c.is_control()),
                ) {
                    if name.chars().count() < crate::workspace_settings::MAX_NAME {
                        name.push(ch);
                    }
                }
            }
        }
        self.draw_launcher(qh, RepaintReason::Keyboard);
    }

    fn save_workspaces(&mut self, qh: &QueueHandle<Self>) {
        crate::workspace_settings::save(&self.workspace_config);
        // Workspaces niri has already are moved now; new ones once niri
        // reports them after reloading its config.
        self.workspace_reorder_sent = None;
        self.order_named_workspaces();
        if self.refresh_workspace_icons() {
            self.draw_panel(qh, RepaintReason::Pointer);
        }
    }
}
