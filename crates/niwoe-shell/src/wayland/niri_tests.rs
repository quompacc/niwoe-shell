use super::*;
use niwoe_niri::{Event, Model};

fn workspace(id: u64, idx: u8, focused: bool) -> niwoe_niri::Workspace {
    niwoe_niri::Workspace {
        id,
        idx,
        name: None,
        output: Some("Virtual-1".into()),
        is_urgent: false,
        is_active: focused,
        is_focused: focused,
        active_window_id: None,
    }
}

fn window(id: u64, workspace_id: u64, focused: bool) -> niwoe_niri::Window {
    serde_json::from_value(serde_json::json!({
        "id": id, "title": format!("T{id}"), "app_id": "kitty", "pid": null,
        "workspace_id": workspace_id, "is_focused": focused, "is_floating": false,
        "is_urgent": false,
        "layout": {"pos_in_scrolling_layout": null, "tile_size": [1.0, 1.0],
                   "window_size": [1, 1], "tile_pos_in_workspace_view": null,
                   "window_offset_in_tile": [0.0, 0.0]},
        "focus_timestamp": null
    }))
    .unwrap()
}

#[test]
fn snapshot_maps_niri_ids_to_workspace_numbers() {
    let mut model = Model::default();
    model.apply(Event::WorkspacesChanged {
        workspaces: vec![
            workspace(10, 1, false),
            workspace(20, 2, true),
            workspace(30, 3, false),
        ],
    });
    model.apply(Event::WindowsChanged {
        windows: vec![
            window(1, 10, false),
            window(2, 10, false),
            window(3, 20, true),
        ],
    });
    let snap = snapshot(&model);
    assert_eq!(snap.active_workspace, 2);
    assert_eq!(
        snap.workspaces
            .iter()
            .map(|w| (w.workspace, w.name.as_str()))
            .collect::<Vec<_>>(),
        [(1, "1"), (2, "2"), (3, "3")]
    );
    assert_eq!(
        snap.windows
            .iter()
            .map(|w| (w.id.as_str(), w.workspace))
            .collect::<Vec<_>>(),
        [("1", 1), ("2", 1), ("3", 2)]
    );
    assert_eq!(&snap.workspace_window_counts[..3], &[2, 1, 0]);
    assert_eq!(snap.focused_window_id.as_deref(), Some("3"));
}

#[test]
fn empty_model_shows_workspace_one() {
    let snap = snapshot(&Model::default());
    assert_eq!(snap.active_workspace, 1);
    assert!(snap.windows.is_empty() && snap.focused_window_id.is_none());
}

#[test]
fn popups_close_when_a_window_takes_focus_or_the_workspace_changes() {
    let some = |id: &str| Some(id.to_string());
    // A different window got the focus.
    assert!(moves_on_from_popups(&None, &some("1"), 1, 1));
    assert!(moves_on_from_popups(&some("1"), &some("2"), 1, 1));
    // Another workspace became active.
    assert!(moves_on_from_popups(&some("1"), &some("1"), 1, 2));
    // A popup taking the keyboard leaves no window focused: stays open.
    assert!(!moves_on_from_popups(&some("1"), &None, 1, 1));
    // Nothing moved.
    assert!(!moves_on_from_popups(&some("1"), &some("1"), 1, 1));
    assert!(!moves_on_from_popups(&None, &None, 1, 1));
}
