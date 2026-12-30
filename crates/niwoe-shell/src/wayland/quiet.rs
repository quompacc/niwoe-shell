//! Give another monitor the focus without moving the pointer. niri puts the
//! pointer in the middle of a monitor whenever one of its actions goes on to
//! that monitor. A workspace activated over ext-workspace-v1, meant for bars
//! like this one, leaves the pointer alone. So the workspace an action goes
//! to is activated that way first; the action itself then stays on its
//! monitor.
//!
//! The connection lives only for one switch: kept open, it would have to be
//! read after every change of a workspace.

use std::path::Path;

use niwoe_niri::{Action, Window, Workspace, WorkspaceReferenceArg as To};
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::{wl_output, wl_registry};
use wayland_client::{event_created_child, Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols::ext::workspace::v1::client::{
    ext_workspace_group_handle_v1::{self as group, ExtWorkspaceGroupHandleV1 as Group},
    ext_workspace_handle_v1::{self as handle, ExtWorkspaceHandleV1 as Handle},
    ext_workspace_manager_v1::{self as manager, ExtWorkspaceManagerV1 as Manager},
};

type Error = Box<dyn std::error::Error>;

/// Before `action`: when it goes to another monitor, go there quietly.
pub(super) fn ahead_of(path: &Path, action: &Action) -> Result<(), Error> {
    if !matches!(
        action,
        Action::FocusWindow { .. } | Action::FocusWorkspace { .. }
    ) {
        return Ok(());
    }
    let workspaces = niwoe_niri::workspaces(path)?;
    let first = workspaces.first().and_then(|w| w.output.as_ref());
    if workspaces.iter().all(|w| w.output.as_ref() == first) {
        return Ok(());
    }
    let windows = match action {
        Action::FocusWindow { .. } => niwoe_niri::windows(path)?,
        _ => Vec::new(),
    };
    match elsewhere(action, &workspaces, &windows) {
        Some(workspace) => activate(workspace),
        None => Ok(()),
    }
}

/// The workspace an action goes to, when that is on another monitor.
fn elsewhere<'a>(
    action: &Action,
    workspaces: &'a [Workspace],
    windows: &[Window],
) -> Option<&'a Workspace> {
    let to = match action {
        Action::FocusWindow { id } => {
            let on = windows.iter().find(|w| w.id == *id)?.workspace_id?;
            workspaces.iter().find(|w| w.id == on)
        }
        Action::FocusWorkspace { reference, .. } => workspaces.iter().find(|w| match reference {
            To::Id(id) => w.id == *id,
            To::Name(name) => w.name.as_ref() == Some(name),
            // niri counts on the monitor with the focus.
            To::Index(_) => false,
        }),
        _ => None,
    }?;
    let focused = workspaces.iter().find(|w| w.is_focused)?;
    (to.output != focused.output).then_some(to)
}

/// What niri tells of itself over the protocol.
#[derive(Default)]
struct Seen {
    outputs: Vec<(wl_output::WlOutput, String)>,
    /// Which monitor a group stands for, and which workspaces are in it.
    monitors: Vec<(Group, wl_output::WlOutput)>,
    members: Vec<(Group, Handle)>,
    names: Vec<(Handle, String)>,
    places: Vec<(Handle, u32)>,
}

impl Seen {
    fn find(&self, workspace: &Workspace) -> Option<&Handle> {
        // niri gives only named workspaces an id: their name.
        if let Some(name) = &workspace.name {
            return self.names.iter().find(|(_, n)| n == name).map(|(h, _)| h);
        }
        let output = workspace.output.as_ref()?;
        let (output, _) = self.outputs.iter().find(|(_, name)| name == output)?;
        let (group, _) = self.monitors.iter().find(|(_, on)| on == output)?;
        let index = u32::from(workspace.idx).checked_sub(1)?;
        let there = |h: &Handle| self.members.iter().any(|(g, m)| g == group && m == h);
        let mut places = self.places.iter();
        places
            .find(|(h, at)| *at == index && there(h))
            .map(|(h, _)| h)
    }
}

fn activate(workspace: &Workspace) -> Result<(), Error> {
    let connection = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<Seen>(&connection)?;
    let qh = queue.handle();
    let outputs = globals.contents().clone_list();
    let wanted = wl_output::WlOutput::interface().name;
    for output in outputs.iter().filter(|g| g.interface == wanted) {
        // The name came with version 4.
        let version = output.version.min(4);
        globals
            .registry()
            .bind::<wl_output::WlOutput, _, _>(output.name, version, &qh, ());
    }
    let manager: Manager = globals.bind(&qh, 1..=1, ())?;
    let mut seen = Seen::default();
    queue.roundtrip(&mut seen)?;
    let handle = seen.find(workspace).ok_or("niri did not name it")?;
    handle.activate();
    manager.commit();
    queue.roundtrip(&mut seen)?;
    Ok(())
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Seen {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_output::WlOutput, ()> for Seen {
    fn event(
        seen: &mut Self,
        output: &wl_output::WlOutput,
        event: wl_output::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_output::Event::Name { name } = event {
            seen.outputs.push((output.clone(), name));
        }
    }
}

impl Dispatch<Manager, ()> for Seen {
    fn event(
        _: &mut Self,
        _: &Manager,
        _: manager::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }

    event_created_child!(Self, Manager, [
        manager::EVT_WORKSPACE_GROUP_OPCODE => (Group, ()),
        manager::EVT_WORKSPACE_OPCODE => (Handle, ()),
    ]);
}

impl Dispatch<Group, ()> for Seen {
    fn event(
        seen: &mut Self,
        at: &Group,
        event: group::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            group::Event::OutputEnter { output } => seen.monitors.push((at.clone(), output)),
            group::Event::WorkspaceEnter { workspace } => {
                seen.members.push((at.clone(), workspace));
            }
            _ => {}
        }
    }
}

impl Dispatch<Handle, ()> for Seen {
    fn event(
        seen: &mut Self,
        at: &Handle,
        event: handle::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            handle::Event::Id { id } => seen.names.push((at.clone(), id)),
            // The second number counts from the top.
            handle::Event::Coordinates { coordinates } => {
                if let Some(at_top) = coordinates.as_chunks::<4>().0.get(1) {
                    seen.places.push((at.clone(), u32::from_ne_bytes(*at_top)));
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn workspace(id: u64, output: &str, focused: bool) -> Workspace {
        Workspace {
            id,
            idx: 1,
            name: None,
            output: Some(output.into()),
            is_urgent: false,
            is_active: true,
            is_focused: focused,
            active_window_id: None,
        }
    }

    #[test]
    fn only_a_step_to_another_monitor_needs_it() {
        let all = [workspace(1, "A", true), workspace(2, "B", false)];
        let to = |id| {
            let action = Action::FocusWorkspace {
                reference: To::Id(id),
                skip_animation: false,
            };
            elsewhere(&action, &all, &[]).map(|w| w.id)
        };
        assert_eq!((to(1), to(2), to(3)), (None, Some(2), None));
    }
}
