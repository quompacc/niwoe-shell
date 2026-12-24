impl NiwoeShell {
    fn dispatch_workspace_action(
        &mut self,
        qh: &QueueHandle<Self>,
        action: crate::workspace_settings::PageAction,
    ) {
        use crate::workspace_settings::{self as ws, PageAction};
        let open = self.workspace_settings.open;
        // Anything else done takes the question back.
        self.workspace_settings.deleting = action == PageAction::Delete;
        let changed = match (action, open) {
            (PageAction::Add, _) => {
                let added = ws::add(&mut self.workspace_settings.config);
                if added {
                    self.workspace_settings.open = Some(self.workspace_settings.config.len() - 1);
                }
                added
            }
            (PageAction::Open(index), _) => {
                if index < self.workspace_settings.config.len() {
                    self.workspace_settings.open = Some(index);
                }
                false
            }
            (PageAction::Back, _) => {
                self.close_workspace_details();
                false
            }
            (PageAction::Rename, Some(index)) => {
                self.workspace_settings.rename = self
                    .workspace_settings.config
                    .get(index)
                    .map(|workspace| workspace.name.clone());
                false
            }
            (PageAction::DeleteNow, Some(index)) => {
                let removed = ws::remove(&mut self.workspace_settings.config, index);
                self.close_workspace_details();
                removed
            }
            (PageAction::Unassign(app), Some(index)) => {
                ws::unassign(&mut self.workspace_settings.config, index, app)
            }
            (PageAction::Symbol(n), Some(index)) => {
                let symbol = crate::workspace_bar::SYMBOLS.get(n);
                match (symbol, self.workspace_settings.config.get_mut(index)) {
                    (Some((name, _)), Some(workspace)) if workspace.symbol != *name => {
                        workspace.symbol = (*name).to_string();
                        true
                    }
                    _ => false,
                }
            }
            (PageAction::Bar(choice), _) => {
                self.change_workspace_bar(qh, |bar| match choice {
                    ws::BarChoice::Shows(shows) => bar.shows = Some(shows),
                    ws::BarChoice::StartEmpty(on) => bar.start_empty = on,
                    ws::BarChoice::OthersFree(on) => bar.others_free = on,
                    ws::BarChoice::Fetch(on) => bar.fetch = on,
                });
                false
            }
            (PageAction::Assign(n), Some(index)) => {
                let app = ws::candidates(&self.workspace_settings.config, index, &self.launcher.state.apps)
                    .get(n)
                    .map(|app| (*app).clone());
                let given = app.is_some_and(|app| {
                    ws::assign(&mut self.workspace_settings.config, index, &app)
                });
                if given {
                    // Its open windows come along.
                    let new = self.workspace_settings.config[index].apps.last().cloned();
                    self.workspace_settings.gather.extend(new);
                }
                given
            }
            _ => false,
        };
        if changed {
            self.save_workspaces(qh);
        }
        self.draw_launcher(qh, RepaintReason::Pointer);
    }

    pub(crate) fn close_workspace_details(&mut self) {
        self.workspace_settings.open = None;
        self.workspace_settings.rename = None;
        self.workspace_settings.deleting = false;
    }

    /// Take the typed name: niri renames the workspace first, so its
    /// windows stay on it, then the files follow.
    pub(crate) fn commit_workspace_rename(&mut self, qh: &QueueHandle<Self>) {
        let (Some(index), Some(typed)) = (
            self.workspace_settings.open,
            self.workspace_settings.rename.take(),
        ) else {
            return;
        };
        let old = self.workspace_settings.config.get(index).map(|w| w.name.clone());
        if let Some(old) = old {
            if crate::workspace_settings::rename(&mut self.workspace_settings.config, index, &typed) {
                let new = self.workspace_settings.config[index].name.clone();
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
            Keysym::Escape => self.workspace_settings.rename = None,
            Keysym::BackSpace => {
                if let Some(name) = self.workspace_settings.rename.as_mut() {
                    name.pop();
                }
            }
            _ => {
                if let (Some(name), Some(ch)) = (
                    self.workspace_settings.rename.as_mut(),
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

    /// Move a row of the list; `done` saves the new order.
    pub(crate) fn move_workspace_row(
        &mut self,
        qh: &QueueHandle<Self>,
        from: usize,
        to: usize,
        done: bool,
    ) -> bool {
        let moved =
            crate::workspace_settings::move_to(&mut self.workspace_settings.config, from, to);
        if moved {
            // Another row is under the pointer now.
            self.settings.preview_widget_state = None;
            self.invalidate_bars();
            self.draw_panel(qh, RepaintReason::Pointer);
        }
        if done {
            self.save_workspaces(qh);
        }
        self.draw_launcher(qh, RepaintReason::Pointer);
        moved
    }

    fn save_workspaces(&mut self, qh: &QueueHandle<Self>) {
        self.save_workspace_settings();
        // Workspaces niri has already are moved now; new ones once niri
        // reports them after reloading its config.
        self.workspace_settings.reorder_sent = None;
        self.order_named_workspaces();
        self.gather_windows(None);
        self.refresh_workspace_icons();
        self.warm_task_icons();
        self.invalidate_bars();
        self.draw_panel(qh, RepaintReason::Pointer);
    }
}
