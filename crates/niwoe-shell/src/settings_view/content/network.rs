fn build_network_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    let facts = ctx.network_state.settings_rows();
    let facts = facts
        .iter()
        .map(|(label, value)| fact_row(*label, value));
    let status = ctx.network_list_status;
    let mut wifi: Vec<_> = ctx
        .wifi_networks
        .iter()
        .take(WIFI_NETWORK_IDS.len())
        .enumerate()
        .map(|(index, network)| wifi_row(index, network))
        .collect();
    if wifi.is_empty() {
        wifi.push(if status.wifi_available {
            FormRow::new(t!("No Wi-Fi network in reach"), "", None)
        } else {
            FormRow::new(
                t!("Wi-Fi list unavailable"),
                t!("The available Wi-Fi networks could not be read."),
                None,
            )
        });
    }
    let mut saved: Vec<_> = ctx
        .network_profiles
        .iter()
        .take(NETWORK_PROFILE_IDS.len())
        .enumerate()
        .map(|(index, profile)| network_profile_row(index, profile))
        .collect();
    if saved.is_empty() {
        saved.push(if status.profiles_available {
            FormRow::new(t!("No saved connections"), "", None)
        } else {
            FormRow::new(
                t!("Profile list unavailable"),
                t!("The saved connections could not be read."),
                None,
            )
        });
    }
    build_form_page(
        ctx,
        vec![
            form_card(ctx, "", facts),
            form_card(ctx, t!("Wi-Fi networks"), wifi),
            form_card(ctx, t!("Saved connections"), saved),
        ],
    )
}
