//! niri as the source of workspaces, windows and focus.
//!
//! niwoe-niri reads niri's event stream on its own thread; events arrive here
//! through a calloop channel, so the shell wakes only when niri reports a
//! change. The shell keeps its one-based workspace numbers: a niri workspace
//! is shown by its index on its output.

use smithay_client_toolkit::reexports::calloop::{channel, EventLoop};
use wayland_client::QueueHandle;

use super::band;
use super::minimize::{self, Homes};
use super::types::{OutputView, WindowInfo, WorkspaceEntry};
use super::{CommitReason, NiwoeShell};

/// The shell's view of the niri model after an event.
#[derive(Debug, Default)]
pub(crate) struct NiriSnapshot {
    /// One view per monitor, each with its workspaces in niri's order.
    pub(crate) views: Vec<OutputView>,
    pub(crate) focused_output: Option<String>,
    pub(crate) windows: Vec<WindowInfo>,
    pub(crate) focused_window_id: Option<String>,
}

pub(crate) fn snapshot(model: &niwoe_niri::Model, homes: &Homes) -> NiriSnapshot {
    let hidden = minimize::hidden(model);
    let workspaces = model.workspaces();
    let mut views: Vec<OutputView> = Vec::new();
    for workspace in &workspaces {
        let output = workspace.output.as_deref().unwrap_or_default();
        let at = views.iter().position(|view| view.output == output);
        let at = at.unwrap_or_else(|| {
            views.push(OutputView {
                output: output.into(),
                ..OutputView::NONE
            });
            views.len() - 1
        });
        // The second part of a workspace counts for the first.
        if band::continues(workspace).is_some() {
            continue;
        }
        // The minimised windows' workspace is shown nowhere.
        if hidden.is_some_and(|hidden| hidden.id == workspace.id) {
            continue;
        }
        let shown = minimize::shown_index(workspace, hidden);
        let view = &mut views[at];
        if workspace.is_active {
            view.active = shown.min(niwoe_config::MAX_WORKSPACES as u8);
        }
        if view.entries.len() < niwoe_config::MAX_WORKSPACES {
            view.entries.push(WorkspaceEntry {
                workspace: shown,
                name: workspace.name.clone().unwrap_or_else(|| shown.to_string()),
                icon: None,
            });
        }
    }
    let windows = model
        .windows()
        .into_iter()
        // The picture of a mirrored monitor is not the user's window.
        .filter(|window| crate::mirror::shows_on(window).is_none())
        .map(|window| {
            let minimized = minimize::home_of(model, homes, window);
            let home = minimized.or_else(|| {
                let on =
                    |workspace: &&&niwoe_niri::Workspace| Some(workspace.id) == window.workspace_id;
                workspaces.iter().find(on).copied()
            });
            let home = home.map(|workspace| band::whole(&workspaces, workspace));
            let output = home.and_then(|workspace| workspace.output.clone());
            let workspace = home
                .map_or(1, |workspace| minimize::shown_index(workspace, hidden))
                .clamp(1, niwoe_config::MAX_WORKSPACES as u8);
            if let Some(view) = views
                .iter_mut()
                .find(|view| Some(&view.output) == output.as_ref())
            {
                let slot = &mut view.counts[workspace as usize - 1];
                *slot = slot.saturating_add(1);
            }
            WindowInfo {
                id: window.id.to_string(),
                title: window.title.clone().unwrap_or_default(),
                workspace,
                output,
                workspace_name: home.and_then(|workspace| workspace.name.clone()),
                minimized: minimized.is_some(),
                app_id: window.app_id.clone(),
            }
        })
        .collect();
    NiriSnapshot {
        views,
        focused_output: model
            .focused_workspace()
            .and_then(|focused| band::whole(&workspaces, focused).output.clone()),
        windows,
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
    pub(super) fn niri_action(&self, action: niwoe_niri::Action) -> bool {
        let result = niwoe_niri::socket_path().and_then(|path| {
            if let Err(error) = super::quiet::ahead_of(&path, &action) {
                tracing::warn!(%error, "the pointer goes to the middle of the monitor");
            }
            niwoe_niri::run_action(&path, action)
        });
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
            reference: self.shown_workspace(workspace),
        })
    }

    /// The workspace shown as `number` on a certain monitor.
    pub(crate) fn niri_focus_workspace_on(&self, output: &str, number: u8) -> bool {
        self.niri_action(niwoe_niri::Action::FocusWorkspace {
            reference: self.workspace_on(Some(output), number),
        })
    }

    pub(crate) fn niri_focus_named_workspace(&self, name: &str) -> bool {
        self.niri_action(niwoe_niri::Action::FocusWorkspace {
            reference: niwoe_niri::WorkspaceReferenceArg::Name(name.into()),
        })
    }

    pub(crate) fn niri_move_workspace_to_monitor(&self, name: &str, output: &str) -> bool {
        self.niri_action(niwoe_niri::Action::MoveWorkspaceToMonitor {
            output: output.into(),
            reference: Some(niwoe_niri::WorkspaceReferenceArg::Name(name.into())),
        })
    }

    /// Put a window on a named workspace; the view follows when it had the
    /// focus.
    pub(crate) fn niri_move_window_to_named(
        &self,
        id: &str,
        workspace: &str,
        follow: bool,
    ) -> bool {
        id.parse().is_ok_and(|id| {
            self.niri_action(niwoe_niri::Action::MoveWindowToWorkspace {
                window_id: Some(id),
                reference: niwoe_niri::WorkspaceReferenceArg::Name(workspace.into()),
                focus: follow,
            })
        })
    }

    /// niri's workspace behind a shown number of the focused monitor.
    fn shown_workspace(&self, number: u8) -> niwoe_niri::WorkspaceReferenceArg {
        self.workspace_on(self.compositor.focused_output.as_deref(), number)
    }

    fn workspace_on(&self, output: Option<&str>, number: u8) -> niwoe_niri::WorkspaceReferenceArg {
        use niwoe_niri::WorkspaceReferenceArg::{Id, Index};
        let model = &self.compositor.model;
        let hidden = minimize::hidden(model);
        let workspaces = model.workspaces();
        let found = workspaces.iter().find(|workspace| {
            workspace.output.as_deref() == output
                && hidden.is_none_or(|hidden| hidden.id != workspace.id)
                && minimize::shown_index(workspace, hidden) == number
        });
        found.map_or(Index(number), |workspace| Id(workspace.id))
    }

    /// Focus a window; niri switches to its workspace on the way.
    pub(crate) fn niri_focus_window(&self, id: &str) -> bool {
        id.parse().is_ok_and(|id| {
            if self.is_minimized(id) {
                return self.restore_window(id, true);
            }
            self.niri_action(niwoe_niri::Action::FocusWindow { id })
        })
    }

    /// Ask a window to close, as its own close button does.
    pub(crate) fn niri_close_window(&self, id: &str) -> bool {
        id.parse()
            .is_ok_and(|id| self.niri_action(niwoe_niri::Action::CloseWindow { id: Some(id) }))
    }

    pub(crate) fn niri_move_window_to_workspace(&self, id: &str, workspace: u8) -> bool {
        id.parse().is_ok_and(|id| {
            self.niri_action(niwoe_niri::Action::MoveWindowToWorkspace {
                window_id: Some(id),
                reference: self.shown_workspace(workspace),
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
        let opened = match &event {
            niwoe_niri::Event::WindowOpenedOrChanged { window } => {
                self.note_free_window(window);
                let known = self.compositor.model.windows();
                (!known.iter().any(|w| w.id == window.id)).then_some(window.id)
            }
            _ => None,
        };
        let sized = matches!(event, niwoe_niri::Event::WindowLayoutsChanged { .. });
        let change = self.compositor.model.apply(event);
        if change.windows || sized {
            self.tend_free_windows();
        }
        if change.workspaces || change.windows || sized {
            self.tend_band();
        }
        if !change.workspaces && !change.windows {
            return false;
        }
        let hub_target = self.hub_selection_target();
        self.tend_minimized();
        if let Some(opened) = opened {
            self.cascade_window(opened);
        }
        let next = snapshot(&self.compositor.model, &self.compositor.homes);
        let focused_before = self.compositor.focused_output.clone();
        let focus_before = std::mem::replace(
            &mut self.compositor.focused_window_id,
            next.focused_window_id,
        );
        let active_before = self.compositor.active_workspace;
        self.compositor.windows = next.windows;
        self.compositor.views = next.views;
        // niri names no focus while a monitor goes; keep the last one then.
        if next.focused_output.is_some() {
            self.compositor.focused_output = next.focused_output;
        }
        self.show_focused_view();
        self.set_up_workspace_bar();
        self.refresh_workspace_icons();
        self.order_named_workspaces();
        self.gather_windows(opened);
        // A window taking the focus (a new one opening, a click on one) or
        // a switch to another workspace moves on from the desktop menu and
        // the calendar and workspace popups. A popup taking the keyboard
        // leaves no window focused: that keeps it open.
        let followed_click = focus_before != self.compositor.focused_window_id
            && std::mem::take(&mut self.compositor.switched_by_click);
        let moved_on = if followed_click {
            false
        } else if self.compositor.focused_output == focused_before {
            moves_on_from_popups(
                &focus_before,
                &self.compositor.focused_window_id,
                active_before,
                self.compositor.active_workspace,
            )
        } else {
            // Another monitor got the focus: also by the click that opened
            // the popup there, which then stays.
            true
        };
        if moved_on {
            self.close_popups_moved_on_from(self.compositor.focused_output == focused_before);
        }
        self.compositor.workspace_state_received = true;
        self.compositor.occupied_state_available = true;
        self.update_focused_title();
        self.warm_task_icons();
        self.invalidate_bars();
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

impl NiwoeShell {
    /// Close the desktop menu, the calendar and the workspace popup; after
    /// the focus went to another monitor only those not on it.
    fn close_popups_moved_on_from(&mut self, same_output: bool) {
        let focused = self.compositor.focused_output.as_deref();
        let focused = self
            .screens
            .iter()
            .find(|s| Some(s.name.as_str()) == focused)
            .map(|s| s.output.clone());
        let left = |output: &Option<wayland_client::protocol::wl_output::WlOutput>| {
            same_output || focused.is_none() || *output != focused
        };
        let s = &self.surfaces;
        let (menu, calendar, workspace) = (
            left(&s.desktop_menu.output),
            left(&s.calendar.output),
            left(&s.workspace.output),
        );
        if menu {
            self.close_desktop_menu();
        }
        if calendar {
            self.close_calendar_popup(CommitReason::Input);
        }
        if workspace {
            self.close_workspace_popup(CommitReason::Input);
        }
    }

    /// Take the focused monitor's workspaces for everything that shows only
    /// one monitor: the Hub, the workspace popup, the settings.
    pub(crate) fn show_focused_view(&mut self) {
        let focused = self.compositor.focused_output.as_deref();
        let views = &self.compositor.views;
        let Some(view) = views
            .iter()
            .find(|view| Some(view.output.as_str()) == focused)
            .or_else(|| views.first())
        else {
            self.workspace_popup.state.entries.clear();
            return;
        };
        if view.active != self.compositor.active_workspace {
            self.compositor.active_workspace = view.active;
            self.compositor.workspace_indicator_dirty = true;
        }
        self.workspace_popup.state.entries.clone_from(&view.entries);
        self.compositor.workspace_window_counts = view.counts;
        self.update_occupied_workspaces();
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
