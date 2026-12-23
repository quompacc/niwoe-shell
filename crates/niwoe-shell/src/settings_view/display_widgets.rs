fn display_mode_label(mode: &OutputModeState) -> String {
    let refresh = mode
        .refresh_millihz
        .map(|millihz| format!("{} Hz", niwoe_i18n::decimal(millihz as f64 / 1000.0, 2)))
        .unwrap_or_else(|| t!("Refresh rate unknown").to_string());
    format!("{} × {} · {}", mode.width, mode.height, refresh)
}

fn selected_display_mode(output: &OutputWorkspaceState) -> Option<&OutputModeState> {
    output
        .modes
        .iter()
        .find(|mode| mode.current)
        .or_else(|| {
            output.modes.iter().find(|mode| {
                mode.width == output.width
                    && mode.height == output.height
                    && mode.refresh_millihz == output.refresh_millihz
            })
        })
        .or_else(|| {
            output
                .modes
                .iter()
                .find(|mode| mode.width > 0 && mode.height > 0)
        })
}
