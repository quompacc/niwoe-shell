//! Minimised windows. NIWOE's own compositor minimises by itself and only
//! speaks of such a workspace. niri 26.04 cannot minimise, so the shell keeps them
//! on a workspace of its own that it shows nowhere: named while windows lie
//! on it, gone again with the last one. The windows keep their size and,
//! when they float, their place.
//!
//! What niri still does with it: its overview shows the workspace, and who
//! walks onto it with the keyboard, or a program that asks for the focus
//! there, brings the window back.

use std::collections::HashMap;

use niwoe_niri::{Action, Model, Window, Workspace, WorkspaceReferenceArg as To};

use super::NiwoeShell;

/// Its name in niri.
pub(crate) const HIDDEN: &str = "niwoe-minimized";
/// Where a minimised window came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Home {
    pub(crate) workspace: u64,
    /// niri has reported it on the hidden workspace.
    arrived: bool,
}

pub(crate) type Homes = HashMap<u64, Home>;

pub(crate) fn hidden(model: &Model) -> Option<&Workspace> {
    let is_hidden = |workspace: &&Workspace| workspace.name.as_deref() == Some(HIDDEN);
    model.workspaces().into_iter().find(is_hidden)
}

/// The number a workspace is shown with: its index on its monitor, without
/// the hidden one before it.
pub(crate) fn shown_index(workspace: &Workspace, hidden: Option<&Workspace>) -> u8 {
    let behind = hidden.is_some_and(|h| h.output == workspace.output && h.idx < workspace.idx);
    workspace.idx - u8::from(behind)
}

/// The workspace a minimised window belongs to: where it came from, else
/// the one in view on the monitor it lies on.
pub(crate) fn home_of<'a>(
    model: &'a Model,
    homes: &Homes,
    window: &Window,
) -> Option<&'a Workspace> {
    let hidden = hidden(model)?;
    if window.workspace_id != Some(hidden.id) {
        return None;
    }
    let all = model.workspaces();
    let home = homes.get(&window.id).map(|home| home.workspace);
    let known = all.iter().find(|workspace| Some(workspace.id) == home);
    let in_view = || {
        all.iter()
            .find(|w| w.output == hidden.output && w.is_active && w.id != hidden.id)
            .or_else(|| all.iter().find(|w| w.is_focused && w.id != hidden.id))
            .or_else(|| {
                all.iter()
                    .find(|w| w.output == hidden.output && w.id != hidden.id)
            })
    };
    known.or_else(in_view).copied()
}

/// Forget windows that closed or came back by another way.
fn settle(homes: &mut Homes, model: &Model) {
    let hidden = hidden(model).map(|workspace| workspace.id);
    let windows = model.windows();
    homes.retain(|id, home| {
        let Some(window) = windows.iter().find(|window| window.id == *id) else {
            return false;
        };
        if hidden.is_some() && window.workspace_id == hidden {
            home.arrived = true;
        }
        !home.arrived || (hidden.is_some() && window.workspace_id == hidden)
    });
}

/// What the hidden workspace needs next.
#[derive(Debug, PartialEq)]
pub(crate) enum Chore {
    /// It came into view: bring back the window that has the focus there.
    Restore(u64),
    /// Nothing lies on it any more: an ordinary workspace again.
    Dissolve,
    /// Keep it behind those in use, so their numbers stay as shown.
    MoveTo(usize),
}

fn chore(model: &Model, homes: &Homes) -> Option<Chore> {
    let hidden = hidden(model)?;
    let windows = model.windows();
    let mut on_it = windows
        .iter()
        .filter(|window| window.workspace_id == Some(hidden.id))
        .peekable();
    if on_it.peek().is_none() {
        // niri may tell of the name before it tells of the window.
        return homes.is_empty().then_some(Chore::Dissolve);
    }
    if hidden.is_active {
        let front = hidden.active_window_id;
        let window = on_it.clone().find(|window| Some(window.id) == front);
        return window
            .or_else(|| on_it.next())
            .map(|w| Chore::Restore(w.id));
    }
    let all = model.workspaces();
    let last = all
        .iter()
        .rfind(|workspace| workspace.output == hidden.output)?;
    // niri keeps one empty workspace at the end; in view it is in use.
    let place = if last.is_active || last.id == hidden.id {
        last.idx
    } else {
        last.idx - 1
    };
    (place != hidden.idx).then_some(Chore::MoveTo(usize::from(place)))
}

impl NiwoeShell {
    /// Put a window out of sight; the taskbar and the Hub bring it back.
    pub(crate) fn minimize_window(&mut self, id: &str) {
        let Ok(id) = id.parse::<u64>() else {
            return;
        };
        let model = &self.compositor.model;
        let workspaces = model.workspaces();
        let windows = model.windows();
        let home = windows
            .iter()
            .find(|window| window.id == id)
            .and_then(|window| window.workspace_id)
            .and_then(|home| workspaces.iter().find(|workspace| workspace.id == home));
        let Some(home) = home else {
            return;
        };
        let known = hidden(model);
        if known.is_some_and(|hidden| hidden.id == home.id) {
            return;
        }
        if crate::session_env::on_niwoe() {
            let home = Home {
                workspace: home.id,
                arrived: false,
            };
            self.compositor.homes.insert(id, home);
            self.niri_action(Action::MoveWindowToWorkspace {
                window_id: Some(id),
                reference: To::Name(HIDDEN.into()),
                focus: false,
            });
            return;
        }
        // Else the empty one niri keeps at the end of the monitor.
        let empty = || {
            workspaces.iter().copied().rfind(|workspace| {
                workspace.output == home.output && workspace.name.is_none() && !workspace.is_active
            })
        };
        let used = |id| windows.iter().any(|window| window.workspace_id == Some(id));
        let Some(place) = known
            .or_else(empty)
            .filter(|w| known.is_some() || !used(w.id))
        else {
            tracing::warn!("minimise: no empty workspace to use");
            return;
        };
        let (place, name_it, workspace) = (place.id, known.is_none(), home.id);
        let home = Home {
            workspace,
            arrived: false,
        };
        self.compositor.homes.insert(id, home);
        let moved = self.niri_action(Action::MoveWindowToWorkspace {
            window_id: Some(id),
            reference: To::Id(place),
            focus: false,
        });
        if !moved {
            self.compositor.homes.remove(&id);
        } else if name_it {
            self.niri_action(Action::SetWorkspaceName {
                name: HIDDEN.into(),
                workspace: Some(To::Id(place)),
            });
        }
    }

    /// Bring a minimised window back to where it was, with the focus.
    pub(crate) fn restore_window(&self, id: u64, focus: bool) -> bool {
        // It knows by itself where the window was.
        if crate::session_env::on_niwoe() {
            return self.niri_action(Action::FocusWindow { id });
        }
        let model = &self.compositor.model;
        let windows = model.windows();
        let home = windows
            .iter()
            .find(|window| window.id == id)
            .and_then(|window| home_of(model, &self.compositor.homes, window));
        let moved = home.is_some_and(|home| {
            self.niri_action(Action::MoveWindowToWorkspace {
                window_id: Some(id),
                reference: To::Id(home.id),
                focus: false,
            })
        });
        // The move alone hands the focus only to a window that had it.
        moved && (!focus || self.niri_action(Action::FocusWindow { id }))
    }

    pub(crate) fn is_minimized(&self, id: u64) -> bool {
        let model = &self.compositor.model;
        hidden(model).is_some_and(|hidden| {
            let windows = model.windows();
            let window = windows.iter().find(|window| window.id == id);
            window.is_some_and(|window| window.workspace_id == Some(hidden.id))
        })
    }

    /// All of them, for a layout without a taskbar.
    pub(crate) fn restore_all_windows(&self) {
        for window in self.compositor.model.windows() {
            if self.is_minimized(window.id) {
                self.restore_window(window.id, false);
            }
        }
    }

    /// The window with the focus, for the key.
    pub(crate) fn minimize_focused(&mut self) {
        if let Some(id) = self.compositor.focused_window_id.clone() {
            self.minimize_window(&id);
        }
    }

    /// After every event: forget what is over, keep the hidden workspace in
    /// its place. A chore that did not take is not sent twice in a row.
    pub(crate) fn tend_minimized(&mut self) {
        // At the start niri tells its workspaces before their windows.
        if self.compositor.model.windows().is_empty() {
            return;
        }
        settle(&mut self.compositor.homes, &self.compositor.model);
        if crate::session_env::on_niwoe() {
            return;
        }
        let next = chore(&self.compositor.model, &self.compositor.homes);
        let next = next.map(|chore| (chore, self.hidden_index()));
        if next.is_some() && next == self.compositor.chore_sent {
            return;
        }
        match &next {
            Some((Chore::Restore(id), _)) => {
                self.restore_window(*id, true);
            }
            Some((Chore::Dissolve, _)) => {
                self.niri_action(Action::UnsetWorkspaceName {
                    reference: Some(To::Name(HIDDEN.into())),
                });
            }
            Some((Chore::MoveTo(index), _)) => {
                self.niri_action(Action::MoveWorkspaceToIndex {
                    index: *index,
                    reference: Some(To::Name(HIDDEN.into())),
                });
            }
            None => {}
        }
        self.compositor.chore_sent = next;
    }

    fn hidden_index(&self) -> u8 {
        hidden(&self.compositor.model).map_or(0, |workspace| workspace.idx)
    }
}

#[cfg(test)]
#[path = "minimize_tests.rs"]
pub(super) mod tests;
