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
fn bounded_static_generation_rejects_late_and_closed_responses() {
    let workspaces = workspaces();
    let windows: Vec<_> = (1..=64).map(|i| window(&i.to_string(), i)).collect();
    let mut hub = HubState::default();
    let first = hub.prepare(&workspaces, &windows, "output1".into());
    assert_eq!(first.len(), PAGE_SIZE);
    assert!(hub
        .prepare(&workspaces, &windows, "output1".into())
        .is_empty());
    assert!(hub.accept(&first[0].0, &first[0].1, 1, 1, &[0; 4]));
    assert_eq!(hub.images.len(), 1);
    for page in 0..16 {
        hub.page = page;
        hub.prepare(&workspaces, &windows, "output1".into());
        assert!(hub.pending.len() <= PAGE_SIZE);
        assert!(hub.images.len() <= PAGE_SIZE);
    }
    assert!(!hub.accept(&first[1].0, &first[1].1, 1, 1, &[0; 4]));
    hub.clear();
    assert!(hub.images.is_empty());
    assert!(hub.pending.is_empty());
    assert!(!hub.accept(&first[0].0, &first[0].1, 1, 1, &[0; 4]));
}
#[test]
fn output_window_end_and_invalid_dimensions_invalidate() {
    let workspaces = workspaces();
    let windows = vec![window("one", 1)];
    let mut hub = HubState::default();
    let first = hub.prepare(&workspaces, &windows, "scale1".into());
    let second = hub.prepare(&workspaces, &windows, "scale2".into());
    assert!(!hub.accept(&first[0].0, "one", 1, 1, &[0; 4]));
    assert!(!hub.accept(&second[0].0, "one", u32::MAX, 1, &[0; 4]));
    hub.clear();
    let pending = hub.prepare(&workspaces, &windows, "scale2".into());
    hub.prepare(&workspaces, &[], "scale2".into());
    assert!(!hub.accept(&pending[0].0, "one", 1, 1, &[0; 4]));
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
fn minimized_or_moved_windows_drop_their_preview_and_pixels_become_rgba() {
    let workspaces = workspaces();
    let mut windows = vec![window("first", 1), window("second", 2)];
    let h = niwoe_tokens::Hub::DEFAULT;
    let mut state = HubState::default();
    let requests = state.prepare(&workspaces, &windows, "output-1".into());
    assert_eq!(requests.len(), 2);
    assert!(!state.accept(&requests[1].0, "second", h.preview_width + 1, 1, &[0; 4]));
    let requests = {
        state.clear();
        state.prepare(&workspaces, &windows, "output-1".into())
    };
    let pixels = [10, 20, 30, 0].repeat((h.preview_width * h.preview_height) as usize);
    assert!(state.accept(
        &requests[1].0,
        "second",
        h.preview_width,
        h.preview_height,
        &pixels
    ));
    assert_eq!(&state.images["second"].data()[..4], &[30, 20, 10, 255]);
    windows[1].minimized = true;
    assert_eq!(
        state
            .prepare(&workspaces, &windows, "output-1".into())
            .len(),
        1
    );
    assert!(state.images.is_empty());
    windows[1].minimized = false;
    windows[1].workspace = 3;
    let moved = state.prepare(&workspaces, &windows, "output-1".into());
    assert_eq!(moved.len(), 2);
    assert_eq!(moved[1].1, "second");
    assert!(state.images.is_empty());
}
#[test]
fn scroll_direction_matches_wayland_and_ignores_horizontal_frames() {
    assert_eq!(scroll_back(1, 15.0), Some(false));
    assert_eq!(scroll_back(-1, -15.0), Some(true));
    assert_eq!(scroll_back(0, 0.25), Some(false));
    assert_eq!(scroll_back(0, -0.25), Some(true));
    assert_eq!(scroll_back(0, 0.0), None);
}
