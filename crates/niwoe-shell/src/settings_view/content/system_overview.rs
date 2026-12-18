fn build_system_overview_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    let row_w = settings_group_inner_width(ctx.content_w);
    let values = ctx.system_info.rows().into_iter().map(|(label, value)| {
        (
            label.to_string(),
            if value.is_empty() || value == "—" {
                "Nicht verfügbar".into()
            } else {
                value.to_string()
            },
        )
    });
    let rows = vec![readonly_settings_rows(values, row_w, None, ctx.pal)];
    build_settings_group_page(
        ctx.content_w,
        ctx.content_h,
        "Geräteinformationen",
        "Grundlegende Daten dieser NIWOE-Installation.",
        Box::new(Container::column(SETTINGS_CHROME.option_gap, rows)),
    )
}
