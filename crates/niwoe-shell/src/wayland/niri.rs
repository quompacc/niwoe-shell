//! niri as the source of workspaces, windows and focus.
//!
//! niwoe-niri reads niri's event stream on its own thread; events arrive here
//! through a calloop channel, so the shell wakes only when niri reports a
//! change. The shell keeps its one-based workspace numbers: a niri workspace
//! is shown by its index on its output.

use smithay_client_toolkit::reexports::calloop::{channel, EventLoop};
use wayland_client::QueueHandle;

use super::{types::WindowInfo, types::WorkspaceEntry, CommitReason, NiwoeShell};

/// The shell's view of the niri model after an event.
#[derive(Debug, Default)]
pub(crate) struct NiriSnapshot {
    pub(crate) active_workspace: u8,
    /// Workspaces of the focused output, in niri's order.
    pub(crate) workspaces: Vec<WorkspaceEntry>,
    pub(crate) windows: Vec<WindowInfo>,
    pub(crate) workspace_window_counts: Vec<u16>,
    pub(crate) focused_window_id: Option<String>,
}

pub(crate) fn snapshot(model: &niwoe_niri::Model) -> NiriSnapshot {
    let index_of = |id: Option<u64>| {
        model
            .workspaces()
            .into_iter()
            .find(|workspace| Some(workspace.id) == id)
            .map(|workspace| workspace.idx)
    };
    let mut counts = vec![0u16; niwoe_config::MAX_WORKSPACES];
    let windows = model
        .windows()
        .into_iter()
        .map(|window| {
            let workspace = index_of(window.workspace_id)
                .unwrap_or(1)
                .clamp(1, niwoe_config::MAX_WORKSPACES as u8);
            let slot = &mut counts[workspace as usize - 1];
            *slot = slot.saturating_add(1);
            WindowInfo {
                id: window.id.to_string(),
                title: window.title.clone().unwrap_or_default(),
                workspace,
                minimized: false,
                app_id: window.app_id.clone(),
            }
        })
        .collect();
    let focused_output = model
        .focused_workspace()
        .and_then(|workspace| workspace.output.clone());
    let workspaces = model
        .workspaces()
        .into_iter()
        .filter(|workspace| focused_output.is_none() || workspace.output == focused_output)
        .take(niwoe_config::MAX_WORKSPACES)
        .map(|workspace| WorkspaceEntry {
            workspace: workspace.idx,
            name: workspace
                .name
                .clone()
                .unwrap_or_else(|| workspace.idx.to_string()),
            icon: None,
        })
        .collect();
    NiriSnapshot {
        workspaces,
        active_workspace: model
            .focused_workspace()
            .map_or(1, |workspace| workspace.idx)
            .min(niwoe_config::MAX_WORKSPACES as u8),
        windows,
        workspace_window_counts: counts,
        focused_window_id: model.focused_window().map(|window| window.id.to_string()),
    }
}

/// Follow niri's event stream. Without niri (for example a nested test
/// session) the shell starts anyway and simply shows no workspaces.
pub(crate) fn insert_niri_source(
    event_loop: &mut EventLoop<'static, NiwoeShell>,
    qh: QueueHandle<NiwoeShell>,
) {
    let path = match niwoe_niri::socket_path() {
        Ok(path) => path,
        Err(error) => {
            tracing::warn!(%error, "niri socket unknown; workspaces stay empty");
            return;
        }
    };
    let (tx, rx) = channel::channel::<niwoe_niri::Event>();
    let stream = match niwoe_niri::spawn_event_stream(&path, move |event| tx.send(event).is_ok()) {
        Ok(stream) => stream,
        Err(error) => {
            tracing::warn!(%error, "niri event stream unavailable; workspaces stay empty");
            return;
        }
    };
    let inserted = event_loop
        .handle()
        .insert_source(rx, move |event, _, shell| match event {
            channel::Event::Msg(event) => {
                if shell.apply_niri_event(event) {
                    crate::redraw_after_ipc(shell, &qh);
                }
                // An event that did not fit: niri sends its full state on
                // a fresh stream, which replaces the model.
                if shell.compositor.model.take_resync() {
                    stream.resync();
                }
            }
            // The reader reconnects by itself; it ends only with niri.
            channel::Event::Closed => tracing::warn!("niri event stream ended for good"),
        });
    if let Err(error) = inserted {
        tracing::warn!(%error, "niri event source could not be registered");
    }
}

impl NiwoeShell {
    /// Send one action to niri. The answer arrives as events, so callers
    /// do not mirror the result locally.
    fn niri_action(&self, action: niwoe_niri::Action) -> bool {
        let result =
            niwoe_niri::socket_path().and_then(|path| niwoe_niri::run_action(&path, action));
        if let Err(error) = &result {
            tracing::warn!(%error, "niri action failed");
        }
        result.is_ok()
    }

    /// niri's own screenshot UI picks the region and saves the file.
    pub(crate) fn niri_screenshot(&self) -> bool {
        self.niri_action(niwoe_niri::Action::Screenshot {
            show_pointer: true,
            path: None,
        })
    }

    pub(crate) fn niri_focus_workspace(&self, workspace: u8) -> bool {
        self.niri_action(niwoe_niri::Action::FocusWorkspace {
            reference: niwoe_niri::WorkspaceReferenceArg::Index(workspace),
        })
    }

    /// Focus a window; niri switches to its workspace on the way.
    pub(crate) fn niri_focus_window(&self, id: &str) -> bool {
        id.parse()
            .is_ok_and(|id| self.niri_action(niwoe_niri::Action::FocusWindow { id }))
    }

    pub(crate) fn niri_move_window_to_workspace(&self, id: &str, workspace: u8) -> bool {
        id.parse().is_ok_and(|id| {
            self.niri_action(niwoe_niri::Action::MoveWindowToWorkspace {
                window_id: Some(id),
                reference: niwoe_niri::WorkspaceReferenceArg::Index(workspace),
                focus: false,
            })
        })
    }

    pub(crate) fn niri_move_workspace_to_index(&self, name: &str, index: u8) -> bool {
        self.niri_action(niwoe_niri::Action::MoveWorkspaceToIndex {
            index: usize::from(index),
            reference: Some(niwoe_niri::WorkspaceReferenceArg::Name(name.into())),
        })
    }

    /// Give a workspace a new name; its windows stay on it.
    pub(crate) fn niri_rename_workspace(&self, old: &str, new: &str) -> bool {
        self.niri_action(niwoe_niri::Action::SetWorkspaceName {
            name: new.into(),
            workspace: Some(niwoe_niri::WorkspaceReferenceArg::Name(old.into())),
        })
    }

    /// End the session: niri quits and the login shell returns.
    pub(crate) fn niri_quit(&self) -> bool {
        self.niri_action(niwoe_niri::Action::Quit {
            skip_confirmation: true,
        })
    }

    /// Apply one niri event; true when something visible changed.
    pub(crate) fn apply_niri_event(&mut self, event: niwoe_niri::Event) -> bool {
        if matches!(event, niwoe_niri::Event::ConfigLoaded { failed: false }) {
            self.niri_config_reloaded();
        }
        let change = self.compositor.model.apply(event);
        if !change.workspaces && !change.windows {
            return false;
        }
        let hub_target = self.hub_selection_target();
        let next = snapshot(&self.compositor.model);
        // A window taking the focus (a new one opening, a click on one) or
        // a switch to another workspace moves on from the desktop menu and
        // the calendar and workspace popups. A popup taking the keyboard
        // leaves no window focused: that keeps it open.
        if moves_on_from_popups(
            &self.compositor.focused_window_id,
            &next.focused_window_id,
            self.compositor.active_workspace,
            next.active_workspace,
        ) {
            self.close_desktop_menu();
            if self.calendar.open || self.workspace_popup.open {
                self.close_calendar_popup(CommitReason::Input);
                self.close_workspace_popup(CommitReason::Input);
            }
        }
        if next.active_workspace != self.compositor.active_workspace {
            self.compositor.active_workspace = next.active_workspace;
            self.compositor.workspace_indicator_dirty = true;
        }
        self.compositor.windows = next.windows;
        self.workspace_popup.state.entries = next.workspaces;
        self.refresh_workspace_icons();
        self.order_named_workspaces();
        for (slot, count) in self
            .compositor
            .workspace_window_counts
            .iter_mut()
            .zip(next.workspace_window_counts)
        {
            *slot = count;
        }
        self.compositor.focused_window_id = next.focused_window_id;
        self.compositor.workspace_state_received = true;
        self.compositor.occupied_state_available = true;
        self.update_occupied_workspaces();
        self.update_focused_title();
        self.bar.last_signature = None;
        if self.launcher.state.open {
            self.launcher.dirty = true;
        }
        if self.workspace_popup.open {
            self.workspace_popup.dirty = true;
        }
        self.reconcile_hub_selection(hub_target);
        true
    }
}

/// True when a niri state change should close the transient popups: a
/// window took the focus, or the active workspace changed.
fn moves_on_from_popups(
    old_focus: &Option<String>,
    new_focus: &Option<String>,
    old_workspace: u8,
    new_workspace: u8,
) -> bool {
    (new_focus.is_some() && new_focus != old_focus) || new_workspace != old_workspace
}

#[cfg(test)]
#[path = "niri_tests.rs"]
mod tests;
