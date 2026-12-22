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
    let languages = crate::settings_view::LANGUAGE_OPTIONS
        .iter()
        .map(|(id, language, label)| {
            Box::new(SettingsControl {
                id: Some(id),
                kind: niwoe_ui::widget::ComponentKind::Chip,
                disabled: false,
                label: niwoe_i18n::tr(label).into(),
                selected: *language == ctx.language,
                width: SETTINGS_CHROME.wallpaper_control_width,
            }) as Box<dyn Widget>
        })
        .collect();
    let options = Box::new(Container::column(
        SETTINGS_CHROME.option_gap,
        vec![
            Box::new(Container::row(SETTINGS_CHROME.option_gap, rows)) as Box<dyn Widget>,
            Box::new(SidebarSectionLabel {
                text: t!("LANGUAGE"),
                width: options_w,
                pad_top: SETTINGS_CHROME.group_gap,
            }),
            Box::new(Container::row(SETTINGS_CHROME.option_gap, languages)),
            Box::new(SettingsPageLabel {
                label: t!("Applies to NIWOE itself. Other apps and the login use the system's language.").into(),
                width: options_w,
            }),
        ],
    )) as Box<dyn Widget>;
    build_settings_group_page(
        ctx.content_w,
        ctx.content_h,
        t!("Interface"),
        t!("Dark or light, with the same proportions and the same glass."),
        options,
    )
}
