fn build_theme_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    let options_w = settings_group_inner_width(ctx.content_w);
    let option_w = (options_w - SETTINGS_CHROME.option_gap) / 2;
    let selected = crate::settings_view::theme_mode_index(ctx.current_theme);
    let rows: Vec<Box<dyn Widget>> = crate::settings_view::THEME_MODES
        .iter()
        .enumerate()
        .filter(|(i, (name, _))| *i == 0 || ctx.available_themes.iter().any(|t| t == name))
        .map(|(i, (_, label))| {
            Box::new(ThemeOption {
                index: i,
                name: niwoe_i18n::tr(label).into(),
                preview_is_light: i == 1,
                is_selected: i == selected,
                accent: ctx.pal.accent,
                width: option_w,
            }) as Box<dyn Widget>
        })
        .collect();
    let options = Box::new(Container::row(SETTINGS_CHROME.option_gap, rows)) as Box<dyn Widget>;
    build_settings_group_page(
        ctx.content_w,
        ctx.content_h,
        t!("Interface"),
        t!("Dark or light, with the same proportions and the same glass."),
        options,
    )
}
