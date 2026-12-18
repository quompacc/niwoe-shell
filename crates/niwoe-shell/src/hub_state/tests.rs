use super::*;
fn entries() -> Vec<WorkspaceEntry> {
    (1..=64)
        .map(|i| WorkspaceEntry {
            workspace: i,
            name: if i == 64 {
                "Notizen".into()
            } else {
                i.to_string()
            },
        })
        .collect()
}
fn workspaces() -> Vec<u8> {
    (1..=64).collect()
}
fn window(id: &str, workspace: u8) -> WindowInfo {
    WindowInfo {
        id: id.into(),
        workspace,
        title: format!("Dokument {id}"),
        app_id: Some("editor".into()),
        minimized: false,
    }
}
#[test]
fn page_stays_inside_the_workspace_list() {
    let mut hub = HubState {
        page: 99,
        selected: None,
    };
    hub.clamp_page(workspaces().len());
    assert_eq!(hub.page, 64usize.div_ceil(PAGE_SIZE) - 1);
    hub.clamp_page(0);
    assert_eq!(hub.page, 0);
}
#[test]
fn search_finds_named_workspaces_and_keeps_minimized_window_identity() {
    let mut workspaces = entries();
    workspaces.swap(0, 63);
    let mut w = window("notes", 64);
    w.minimized = true;
    let hidden = Default::default();
    let rows = search(&workspaces, &[w.clone()], &[], "notiz", &hidden);
    assert_eq!(rows[0].target, Target::Workspace(64));
    let rows = search(&workspaces, &[], &[], "Arbeitsbereich 7", &hidden);
    assert_eq!(rows[0].target, Target::Workspace(7));
    let rows = search(&workspaces, &[w], &[], "NOTES", &hidden);
    assert_eq!(rows[0].target, Target::Window("notes".into()));
    assert!(rows[0].detail.contains("Minimiert"));
}

#[test]
fn minimized_windows_do_not_name_their_workspace() {
    let mut windows = vec![window("first", 2), window("second", 2)];
    assert_eq!(
        preview_window(2, &windows).map(|w| w.id.as_str()),
        Some("first")
    );
    windows[0].minimized = true;
    assert_eq!(
        preview_window(2, &windows).map(|w| w.id.as_str()),
        Some("second")
    );
    windows[1].minimized = true;
    assert!(preview_window(2, &windows).is_none());
}
#[test]
fn scroll_direction_matches_wayland_and_ignores_horizontal_frames() {
    assert_eq!(scroll_back(1, 15.0), Some(false));
    assert_eq!(scroll_back(-1, -15.0), Some(true));
    assert_eq!(scroll_back(0, 0.25), Some(false));
    assert_eq!(scroll_back(0, -0.25), Some(true));
    assert_eq!(scroll_back(0, 0.0), None);
}
