#[test]
fn panel_active_workspace_prefers_focused_output_id() {
    let active = select_panel_active_workspace(
        1,
        true,
        Some(2),
        &[
            OutputWorkspaceState {
                output_id: 1,
                output_name: Some("eDP-1".to_string()),
                active_workspace: 3,
                primary: true,
                focused: false,
                ..Default::default()
            },
            OutputWorkspaceState {
                output_id: 2,
                output_name: Some("HDMI-A-1".to_string()),
                active_workspace: 5,
                primary: false,
                focused: true,
                ..Default::default()
            },
        ],
    );
    assert_eq!(active, 5);
}

#[test]
fn panel_active_workspace_falls_back_to_focused_flag() {
    let active = select_panel_active_workspace(
        1,
        true,
        Some(99),
        &[OutputWorkspaceState {
            output_id: 1,
            output_name: Some("eDP-1".to_string()),
            active_workspace: 4,
            primary: true,
            focused: true,
            ..Default::default()
        }],
    );
    assert_eq!(active, 4);
}

#[test]
fn panel_active_workspace_falls_back_to_primary_output() {
    let active = select_panel_active_workspace(
        2,
        true,
        None,
        &[
            OutputWorkspaceState {
                output_id: 1,
                output_name: Some("eDP-1".to_string()),
                active_workspace: 6,
                primary: true,
                focused: false,
                ..Default::default()
            },
            OutputWorkspaceState {
                output_id: 2,
                output_name: Some("HDMI-A-1".to_string()),
                active_workspace: 3,
                primary: false,
                focused: false,
                ..Default::default()
            },
        ],
    );
    assert_eq!(active, 6);
}

#[test]
fn panel_active_workspace_falls_back_to_first_output() {
    let active = select_panel_active_workspace(
        2,
        true,
        None,
        &[
            OutputWorkspaceState {
                output_id: 10,
                output_name: Some("left".to_string()),
                active_workspace: 7,
                primary: false,
                focused: false,
                ..Default::default()
            },
            OutputWorkspaceState {
                output_id: 11,
                output_name: Some("right".to_string()),
                active_workspace: 1,
                primary: false,
                focused: false,
                ..Default::default()
            },
        ],
    );
    assert_eq!(active, 7);
}

#[test]
fn panel_active_workspace_falls_back_to_legacy_when_unavailable() {
    let active = select_panel_active_workspace(
        8,
        false,
        Some(2),
        &[OutputWorkspaceState {
            output_id: 2,
            output_name: Some("HDMI-A-1".to_string()),
            active_workspace: 3,
            primary: false,
            focused: true,
            ..Default::default()
        }],
    );
    assert_eq!(active, 8);
}

#[test]
fn panel_active_workspace_normalizes_out_of_range() {
    let active = select_panel_active_workspace(
        1,
        true,
        Some(1),
        &[OutputWorkspaceState {
            output_id: 1,
            output_name: Some("eDP-1".to_string()),
            active_workspace: 99,
            primary: true,
            focused: true,
            ..Default::default()
        }],
    );
    assert_eq!(active, niwoe_config::MAX_WORKSPACES as u8);
}
