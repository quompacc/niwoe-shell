fn build_theme_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    let group_w = ctx.content_w as i32 - SETTINGS_CHROME.content_pad * 2;
    let options_w = group_w - SETTINGS_CHROME.group_pad * 2;
    let option_w = (options_w - SETTINGS_CHROME.option_gap) / 2;
    let selected = crate::settings_view::theme_mode_index(ctx.current_theme);
    let rows: Vec<Box<dyn Widget>> = crate::settings_view::THEME_MODES
        .iter()
        .enumerate()
        .filter(|(i, (name, _))| *i == 0 || ctx.available_themes.iter().any(|t| t == name))
        .map(|(i, (_, label))| {
            Box::new(ThemeOption {
                index: i,
                name: (*label).into(),
                preview_is_light: i == 1,
                is_selected: i == selected,
                accent: ctx.pal.accent,
                width: option_w,
            }) as Box<dyn Widget>
        })
        .collect();
    let options = Box::new(Container::row(SETTINGS_CHROME.option_gap, rows)) as Box<dyn Widget>;
    let group = Box::new(SettingsGroupPanel {
        width: group_w,
        height: SETTINGS_CHROME.appearance_group_height,
        children: vec![
            Box::new(SettingsGroupHeading {
                width: options_w,
                title: "Oberfläche",
                description:
                    "Dunkel oder hell, mit denselben Proportionen und demselben Glas."
                        .into(),
            }) as Box<dyn Widget>,
            options,
        ],
    }) as Box<dyn Widget>;
    Box::new(Container::top_viewport(
        ctx.content_w,
        ctx.content_h,
        0,
        SETTINGS_CHROME.content_pad,
        0,
        vec![group],
    ))
}
