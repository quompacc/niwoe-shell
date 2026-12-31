fn build_theme_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    use niwoe_tokens::{Look, World};
    let look = Look::named(ctx.current_theme).unwrap_or(Look::DARK);
    let [dark, light] = LOOK_SIDE_IDS;
    let sides = [
        (dark, t!("Dark"), !look.light),
        (light, t!("Light"), look.light),
    ];
    let sides = segment_row(t!("Colors"), t!("For NIWOE and programs."), sides);
    let c = SETTINGS_CHROME;
    let width = settings_group_width(ctx.content_w);
    let columns = c.wallpaper_grid_columns;
    let worlds = World::ALL.iter().zip(LOOK_WORLD_IDS).enumerate();
    let worlds = worlds.map(|(index, (world, id))| {
        let chosen = index == look.world;
        Box::new(WallpaperRow {
            id: Some(id),
            display_name: niwoe_config::world_name(index).into(),
            thumbnail: world_picture(world).map(std::sync::Arc::new),
            is_selected: chosen,
            row_width: (width - c.option_gap * (columns + 1) as i32) / columns as i32,
            status: if chosen { t!("Selected") } else { "" },
        }) as Box<dyn Widget>
    });
    let worlds = FormCard::grid(
        t!("Color world"),
        worlds.collect(),
        (columns, c.wallpaper_row_height),
        c.option_gap,
        width,
    );
    let mut cards = vec![form_card(ctx, "", [sides]), worlds];
    cards.extend(wallpaper_cards(ctx));
    build_form_page(ctx, cards)
}

/// Both sides of a colour world next to each other: the ground, a card on
/// it and a button.
fn world_picture(world: &niwoe_tokens::World) -> Option<Pixmap> {
    let c = SETTINGS_CHROME;
    let (width, height) = (c.wallpaper_thumbnail_width, c.wallpaper_thumbnail_height);
    // As sharp as the screen: the shapes below are drawn at its scale.
    let len = niwoe_ui::scale::len;
    let mut picture = Pixmap::new(len(width), len(height))?;
    let (half, gap) = (width as i32 / 2, c.option_gap);
    let inside = |area: Rect, by: i32| Rect {
        x: area.x + by,
        y: area.y + by,
        width: area.width - by * 2,
        height: area.height - by * 2,
    };
    for (x, p) in [(0, world.dark), (half, world.light)] {
        let ground = Rect {
            x,
            y: 0,
            width: half,
            height: height as i32,
        };
        let card = inside(ground, gap);
        let lower = Rect {
            y: card.y + card.height / 2,
            height: card.height / 2,
            ..card
        };
        let radius = niwoe_tokens::Radius::DEFAULT.sm;
        for (area, radius, color) in [
            (ground, 0, p.background),
            (card, radius, p.surface_alt),
            (inside(lower, gap / 2), radius, p.accent),
        ] {
            if let Some(path) = rounded_rect_path(area, radius) {
                paint_fill(&mut picture.as_mut(), &path, color);
            }
        }
    }
    Some(picture)
}
