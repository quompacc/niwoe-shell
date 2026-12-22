fn build_wallpaper_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    let c = SETTINGS_CHROME;
    let row_w = settings_group_inner_width(ctx.content_w);
    let mut rows: Vec<Box<dyn Widget>> = Vec::new();
    let modes: Vec<Box<dyn Widget>> = [
        ("wallpaper-mode-fill", t!("Fill"), WallpaperMode::Fill),
        ("wallpaper-mode-fit", t!("Fit"), WallpaperMode::Fit),
        ("wallpaper-mode-center", t!("Center"), WallpaperMode::Center),
        ("wallpaper-mode-tile", t!("Tile"), WallpaperMode::Tile),
    ]
    .into_iter()
    .map(|(id, label, mode)| {
        Box::new(SettingsControl {
            id: Some(id),
            kind: niwoe_ui::widget::ComponentKind::Chip,
            disabled: false,
            label: label.into(),
            selected: mode == ctx.wallpaper_mode,
            width: c.wallpaper_control_width,
        }) as Box<dyn Widget>
    })
    .collect();
    rows.push(Box::new(Container::row(c.option_gap, modes)));
    // The login shows the own picture only when asked: its blurred copy is
    // readable by every local user.
    let mut login: Vec<Box<dyn Widget>> = vec![Box::new(SettingsPageLabel {
        label: t!("Show on the login screen too").into(),
        width: (row_w - (c.volume_preset_width + c.option_gap) * 2).max(0),
    })];
    login.extend(WALLPAPER_ON_LOGIN_OPTIONS.iter().map(|(id, show, label)| {
        Box::new(SettingsControl {
            id: Some(id),
            kind: niwoe_ui::widget::ComponentKind::Chip,
            disabled: false,
            label: niwoe_i18n::tr(label).into(),
            selected: *show == ctx.wallpaper_on_login,
            width: c.volume_preset_width,
        }) as Box<dyn Widget>
    }));
    rows.push(Box::new(Container::row(c.option_gap, login)));
    if crate::wayland::wallpaper_picker_available() {
        rows.push(Box::new(WallpaperBrowseRow { row_width: row_w }));
    }
    let entries = wallpaper_visible_indices(ctx.available_wallpapers, ctx.query);
    let slots = wallpaper_page_size(ctx.content_h);
    let pages = entries.len().div_ceil(slots).max(1);
    let page = ctx.wallpaper_page.min(pages - 1);
    let width = (row_w - c.option_gap * (c.wallpaper_grid_columns - 1) as i32)
        / c.wallpaper_grid_columns as i32;
    let cards: Vec<Box<dyn Widget>> = entries
        .iter()
        .skip(page * slots)
        .take(slots)
        .map(|index| {
            let entry = &ctx.available_wallpapers[*index];
            let preview = ctx
                .wallpaper_thumbnails
                .get(*index)
                .filter(|p| p.path == entry.thumbnail_path);
            let selected = ctx.current_wallpaper == Some(entry.apply_path.as_str());
            Box::new(WallpaperRow {
                index: *index,
                display_name: entry.display_name.as_str().into(),
                thumbnail: preview.and_then(|p| p.image.clone()),
                is_selected: selected,
                row_width: width,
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
    let mut pending = cards.into_iter();
    loop {
        let group: Vec<_> = pending.by_ref().take(c.wallpaper_grid_columns).collect();
        if group.is_empty() {
            break;
        }
        rows.push(Box::new(Container::row(c.option_gap, group)));
    }
    if entries.is_empty() {
        rows.push(Box::new(SettingsPlaceholder {
            width: row_w,
            text: t!("No wallpapers found."),
        }));
    }
    let mut footer: Vec<Box<dyn Widget>> = Vec::new();
    for (id, label, disabled) in [
        ("wallpaper-page-previous", t!("Previous"), page == 0),
        ("wallpaper-page-next", t!("Next"), page + 1 == pages),
    ] {
        footer.push(Box::new(SettingsControl {
            id: Some(id),
            kind: niwoe_ui::widget::ComponentKind::Button,
            disabled,
            label: label.into(),
            selected: false,
            width: c.wallpaper_control_width,
        }));
    }
    footer.push(Box::new(SettingsPageLabel {
        label: t!(
            "Page {page} of {pages} · {count} pictures",
            page = page + 1,
            pages = pages,
            count = entries.len()
        ),
        width: (row_w - c.wallpaper_control_width * 2 - c.option_gap * 2).max(0),
    }));
    rows.push(Box::new(Container::row(c.option_gap, footer)));
    build_settings_group_page(
        ctx.content_w,
        ctx.content_h,
        t!("Background"),
        t!("Choose picture and layout. The preview shows the selected picture."),
        Box::new(Container::column(c.option_gap, rows)),
    )
}
