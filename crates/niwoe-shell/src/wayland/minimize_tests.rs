use super::*;
use crate::wayland::niri::snapshot;
use niwoe_niri::Event;

pub(in crate::wayland) fn workspace(
    id: u64,
    idx: u8,
    name: Option<&str>,
    active: bool,
) -> Workspace {
    Workspace {
        id,
        idx,
        name: name.map(str::to_string),
        output: Some("DP-1".into()),
        is_urgent: false,
        is_active: active,
        is_focused: active,
        active_window_id: None,
    }
}

pub(in crate::wayland) fn window(id: u64, workspace: u64, place: Option<(f64, f64)>) -> Window {
    serde_json::from_value(serde_json::json!({
        "id": id, "title": format!("T{id}"), "app_id": "kitty", "pid": null,
        "workspace_id": workspace, "is_focused": false, "is_floating": place.is_some(),
        "is_urgent": false,
        "layout": {"pos_in_scrolling_layout": null, "tile_size": [1.0, 1.0],
                   "window_size": [1, 1], "tile_pos_in_workspace_view": place,
                   "window_offset_in_tile": [0.0, 0.0]},
        "focus_timestamp": null
    }))
    .unwrap()
}

pub(in crate::wayland) fn model(workspaces: Vec<Workspace>, windows: Vec<Window>) -> Model {
    let mut model = Model::default();
    model.apply(Event::WorkspacesChanged { workspaces });
    model.apply(Event::WindowsChanged { windows });
    model
}

fn from(workspace: u64) -> Home {
    Home {
        workspace,
        arrived: false,
    }
}

#[test]
fn a_minimised_window_belongs_where_it_came_from_and_numbers_have_no_gap() {
    let model = model(
        vec![
            workspace(1, 1, None, true),
            workspace(2, 2, None, false),
            workspace(3, 3, Some(HIDDEN), false),
            workspace(4, 4, None, false),
        ],
        vec![window(1, 1, None), window(2, 3, None), window(3, 3, None)],
    );
    let homes = Homes::from([(2, from(2))]);
    let snap = snapshot(&model, &homes);
    let shown: Vec<u8> = snap.views[0].entries.iter().map(|e| e.workspace).collect();
    assert_eq!(shown, [1, 2, 3]);
    assert!(snap.views[0].entries.iter().all(|e| e.name != HIDDEN));
    let find = |id: &str| snap.windows.iter().find(|w| w.id == id).unwrap();
    assert!(!find("1").minimized);
    assert!(find("2").minimized && find("2").workspace == 2);
    // Its home is not known (the shell started anew): the one in view.
    assert!(find("3").minimized && find("3").workspace == 1);
}

#[test]
fn the_hidden_workspace_is_brought_back_or_dissolved_when_it_must() {
    let spaces = |hidden_active: bool| {
        vec![
            workspace(1, 1, None, !hidden_active),
            workspace(3, 2, Some(HIDDEN), hidden_active),
            workspace(4, 3, None, false),
        ]
    };
    let none = Homes::default();
    let lying = |active| model(spaces(active), vec![window(7, 3, None)]);
    assert_eq!(chore(&lying(false), &none), None);
    assert_eq!(chore(&lying(true), &none), Some(Chore::Restore(7)));
    let empty = model(spaces(false), vec![]);
    assert_eq!(chore(&empty, &none), Some(Chore::Dissolve));
    // Named, but niri has not told of the window yet.
    assert_eq!(chore(&empty, &Homes::from([(7, from(1))])), None);
}

#[test]
fn it_stays_behind_every_workspace_in_use() {
    let at = |idx: [u8; 4], active: u64| {
        let one = |id: u64, name| workspace(id, idx[id as usize - 1], name, id == active);
        let spaces = vec![
            one(1, None),
            one(2, None),
            one(3, Some(HIDDEN)),
            one(4, None),
        ];
        chore(&model(spaces, vec![window(7, 3, None)]), &Homes::default())
    };
    assert_eq!(at([1, 2, 3, 4], 1), None);
    assert_eq!(at([1, 3, 2, 4], 1), Some(Chore::MoveTo(3)));
    // The user went on to the empty one at the end: now it is in use.
    assert_eq!(at([1, 2, 3, 4], 4), Some(Chore::MoveTo(4)));
}

#[test]
fn a_home_is_forgotten_once_the_window_is_back_or_closed() {
    let spaces = || {
        vec![
            workspace(1, 1, None, true),
            workspace(3, 2, Some(HIDDEN), false),
        ]
    };
    let mut homes = Homes::from([(7, from(1)), (8, from(1))]);
    settle(&mut homes, &model(spaces(), vec![window(7, 1, None)]));
    assert_eq!(homes.keys().collect::<Vec<_>>(), [&7], "still on its way");
    settle(&mut homes, &model(spaces(), vec![window(7, 3, None)]));
    assert_eq!(homes.len(), 1);
    settle(&mut homes, &model(spaces(), vec![window(7, 1, None)]));
    assert!(homes.is_empty());
}
