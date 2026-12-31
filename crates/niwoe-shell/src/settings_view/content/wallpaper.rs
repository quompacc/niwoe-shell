/// The background's cards on the page "Appearance".
fn wallpaper_cards(ctx: &SettingsContentContext<'_>) -> [FormCard; 2] {
    let modes = [
        ("wallpaper-mode-fill", t!("Fill"), WallpaperMode::Fill),
        ("wallpaper-mode-fit", t!("Fit"), WallpaperMode::Fit),
        ("wallpaper-mode-center", t!("Center"), WallpaperMode::Center),
        ("wallpaper-mode-tile", t!("Tile"), WallpaperMode::Tile),
    ]
    .map(|(id, label, mode)| (id, label, mode == ctx.wallpaper_mode));
    let mut rows = vec![
        segment_row(t!("Placement"), "", modes),
        // The login shows the own picture only when asked: its blurred copy
        // is readable by every local user.
        switch_row(
            t!("Show on the login screen too"),
            "",
            &WALLPAPER_ON_LOGIN_OPTIONS,
            ctx.wallpaper_on_login,
        ),
    ];
    if crate::wayland::wallpaper_picker_available() {
        rows.push(button_row(
            t!("Your own picture"),
            "",
            "wallpaper-browse",
            t!("Choose …"),
        ));
    }
    [
        form_card(ctx, t!("Background"), rows),
        wallpaper_pictures(ctx),
    ]
}

fn wallpaper_pictures(ctx: &SettingsContentContext<'_>) -> FormCard {
    let c = SETTINGS_CHROME;
    let entries = wallpaper_visible_indices(ctx.available_wallpapers, ctx.query);
    if entries.is_empty() {
        let none = FormRow::new(t!("No wallpapers found."), "", None);
        return form_card(ctx, "", [none]);
    }
    let width = settings_group_width(ctx.content_w);
    let columns = c.wallpaper_grid_columns;
    let card_w = (width - c.option_gap * (columns + 1) as i32) / columns as i32;
    let cards = entries
        .into_iter()
        .map(|index| {
            let entry = &ctx.available_wallpapers[index];
            let preview = ctx
                .wallpaper_thumbnails
                .get(index)
                .filter(|p| p.path == entry.thumbnail_path);
            let selected = ctx.current_wallpaper == Some(entry.apply_path.as_str());
            Box::new(WallpaperRow {
                id: WALLPAPER_WIDGET_IDS.get(index).copied(),
                display_name: entry.display_name.as_str().into(),
                thumbnail: preview.and_then(|p| p.image.clone()),
                is_selected: selected,
                row_width: card_w,
                status: if preview.is_none() {
                    t!("Loading preview …")
                } else if preview.is_some_and(|p| p.image.is_none()) {
                    t!("Preview unavailable")
                } else if selected {
                    t!("Selected")
                } else {
                    t!("Wallpaper")
                },
            }) as Box<dyn Widget>
        })
        .collect();
    FormCard::grid(
        "",
        cards,
        (columns, c.wallpaper_row_height),
        c.option_gap,
        width,
    )
}
