fn build_theme_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    let selected = theme_mode_index(ctx.current_theme);
    let modes = THEME_MODES
        .iter()
        .enumerate()
        .filter(|(i, (name, _))| *i == 0 || ctx.available_themes.iter().any(|t| t == name))
        .map(|(i, (_, label))| (THEME_WIDGET_IDS[i], niwoe_i18n::tr(label), i == selected));
    let colors = segment_row(t!("Colors"), t!("For NIWOE and programs."), modes);
    let mut cards = vec![form_card(ctx, "", [colors])];
    cards.extend(wallpaper_cards(ctx));
    build_form_page(ctx, cards)
}
