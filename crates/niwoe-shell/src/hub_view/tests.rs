use super::*;

#[test]
fn workspace_hit_test_uses_same_four_card_geometry() {
    let width = H.width as u32;
    for index in 0..4 {
        let rect = card_rect(index, width);
        assert_eq!(hit_workspace(rect.x + 1, rect.y + 1, width, 9), Some(index));
    }
    assert_eq!(hit_workspace(H.outer_pad, H.outer_pad, width, 9), None);
}

#[test]
fn hub_renders_workspace_and_capability_overview() {
    let workspaces: Vec<_> = ["Entwicklung", "2", "Konstruktion", "4"]
        .into_iter()
        .enumerate()
        .map(|(index, name)| crate::wayland::WorkspaceEntry {
            workspace: index as u8 + 1,
            name: name.into(),
        })
        .collect();
    let windows = vec![WindowInfo {
        id: "preview".into(),
        title: "Konzept.md".into(),
        workspace: 1,
        minimized: false,
        app_id: None,
    }];
    let system = SystemInfo {
        os_name: "Fedora Linux".into(),
        hostname: "niwoe".into(),
        kernel: "Linux".into(),
        uptime: "2 Stunden".into(),
        cpu: "Test CPU".into(),
        memory: "4.0 GiB / 8.0 GiB belegt".into(),
    };
    let width = std::env::var("NIWOE_PREVIEW_WIDTH")
        .ok()
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(H.width as u32);
    let height = std::env::var("NIWOE_PREVIEW_HEIGHT")
        .ok()
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(H.height as u32);
    let mut canvas = vec![0; (width * height * 4) as usize];
    let mut counts = [0; niwoe_config::MAX_WORKSPACES];
    counts[..4].copy_from_slice(&[3, 2, 1, 4]);
    draw_hub(
        &mut canvas,
        width,
        height,
        &workspaces,
        1,
        &counts,
        &windows,
        &system,
        None,
        None,
        &crate::hub_state::HubState::default(),
        &[],
        &crate::icons::IconCache::new(),
        &niwoe_config::ThemeConfig::default(),
    );
    assert!(canvas.as_chunks::<4>().0.iter().any(|pixel| pixel[3] != 0));
    if let Ok(path) = std::env::var("NIWOE_HUB_PREVIEW") {
        for pixel in canvas.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        tiny_skia::Pixmap::from_vec(canvas, tiny_skia::IntSize::from_wh(width, height).unwrap())
            .unwrap()
            .save_png(path)
            .unwrap();
    }
}
