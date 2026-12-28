/// Mouse, touchpad and what the pointer looks like.
fn build_cursor_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    use crate::input_settings as input;
    let cfg = ctx.input;
    let speed = |table, now| chosen(table, move |v| input::same_speed(now, v));
    let mut cards = vec![form_card(
        ctx,
        t!("Mouse"),
        [segment_row(
            t!("Pointer speed"),
            "",
            speed(input::MOUSE_SPEEDS, cfg.mouse_speed),
        )],
    )];
    // Only machines with a touchpad get its settings.
    if ctx.touchpad_present {
        let rows = [
            segment_row(
                t!("Pointer speed"),
                "",
                speed(input::TOUCHPAD_SPEEDS, cfg.touchpad_speed),
            ),
            switch_row(
                t!("Tap to click"),
                "",
                &input::TAP,
                cfg.touchpad_tap.unwrap_or(false),
            ),
            switch_row(
                t!("Natural scrolling"),
                t!("The page follows the fingers."),
                &input::NATURAL_SCROLL,
                cfg.touchpad_natural_scroll.unwrap_or(false),
            ),
        ];
        cards.push(form_card(ctx, t!("Touchpad"), rows));
    }
    let labels = [
        t!("Small · 16 px"),
        t!("Normal · 24 px"),
        t!("Large · 32 px"),
        t!("Very large · 48 px"),
    ];
    let sizes = crate::cursor::CURSOR_SIZE_OPTIONS
        .iter()
        .zip(labels)
        .map(|((px, id, _), label)| (*id, label, *px == ctx.cursor_size));
    let size = list_rows(ctx, LIST_CURSOR_SIZE, (t!("Size"), ""), t!("Not set"), sizes);
    cards.push(form_card(ctx, t!("Mouse pointer"), size));
    cards.push(cursor_theme_card(ctx));
    build_form_page(ctx, cards)
}

/// The pointer themes as pictures.
fn cursor_theme_card(ctx: &SettingsContentContext<'_>) -> FormCard {
    let c = SETTINGS_CHROME;
    let width = settings_group_width(ctx.content_w);
    if ctx.available_cursor_themes.is_empty() {
        let none = FormRow::new(t!("No mouse pointer themes installed."), "", None);
        return form_card(ctx, "", [none]);
    }
    let card_w = (width - c.option_gap * (c.cursor_grid_columns + 1) as i32)
        / c.cursor_grid_columns as i32;
    let current = ctx
        .cursor_previews
        .matches(ctx.available_cursor_themes, ctx.cursor_size);
    let cards = ctx
        .available_cursor_themes
        .iter()
        .take(crate::cursor::CURSOR_THEME_WIDGET_IDS.len())
        .enumerate()
        .map(|(index, name)| {
            let entry = current
                .then(|| ctx.cursor_previews.entries.get(index))
                .flatten();
            let selected = name == ctx.current_cursor_theme;
            Box::new(CursorThemeRow {
                index,
                name: entry.map(|e| e.label.as_str()).unwrap_or(name).into(),
                image: entry.and_then(|e| e.image.clone()),
                status: if entry.is_none() {
                    t!("Loading preview …")
                } else if entry.is_some_and(|e| e.image.is_none()) {
                    t!("Preview unavailable")
                } else {
                    ""
                },
                is_selected: selected,
                row_width: card_w,
            }) as Box<dyn Widget>
        })
        .collect();
    FormCard::grid("", cards, (c.cursor_grid_columns, c.cursor_row_height), c.option_gap, width)
}

/// The mark of the theme in use.
const CHECK: u32 = niwoe_tokens::Panel::DEFAULT.status_icon_size as u32;
const BODY: f32 = niwoe_tokens::Typography::DEFAULT.body_size as f32;

struct CursorThemeRow {
    index: usize,
    name: Box<str>,
    image: Option<std::sync::Arc<Pixmap>>,
    status: &'static str,
    is_selected: bool,
    row_width: i32,
}
impl Widget for CursorThemeRow {
    fn id(&self) -> Option<&'static str> {
        crate::cursor::CURSOR_THEME_WIDGET_IDS
            .get(self.index)
            .copied()
    }
    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            size: UiSize {
                width: ui_length(self.row_width as f32),
                height: ui_length(SETTINGS_CHROME.cursor_row_height as f32),
            },
            ..Default::default()
        }
    }
    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        let base = if self.is_selected {
            Interaction::DEFAULT.selected_tint(theme.palette.surface)
        } else {
            theme.palette.surface
        };
        let background = match state {
            WidgetState::Idle => base,
            WidgetState::Hovered => Interaction::DEFAULT.hover(base),
            WidgetState::Pressed => Interaction::DEFAULT.pressed(base),
        };
        if let Some(path) = rounded_rect_path(area, theme.radius.sm) {
            paint_fill(canvas, &path, background);
            paint_border(
                canvas,
                &path,
                theme.palette.border_subtle(),
                niwoe_tokens::Controls::BORDER as f32,
            );
        }
        let c = SETTINGS_CHROME;
        let side = c.cursor_preview_side;
        let x = area.x + c.option_gap;
        if let Some(image) = &self.image {
            niwoe_ui::effect::paint_image_contain(
                canvas,
                image,
                Rect {
                    x,
                    y: area.y + (area.height - side) / 2,
                    width: side,
                    height: side,
                },
            );
        }
        let text_x = x + side + c.group_gap;
        let mark = c.option_gap + CHECK as i32;
        let line = Rect {
            x: text_x,
            y: area.y,
            width: (area.x + area.width - mark - text_x).max(0),
            height: area.height,
        };
        let p = theme.palette;
        if self.status.is_empty() {
            let name = niwoe_ui::effect::truncate_to_fit(&self.name, line.width, BODY);
            let baseline = niwoe_ui::effect::centered_baseline(line, BODY);
            niwoe_ui::effect::paint_text(canvas, &name, line.x, baseline, BODY, p.text);
        } else {
            let (name, status) = (&self.name, self.status);
            niwoe_ui::effect::paint_text_pair(canvas, line, name, status, p.text, p.text_dim);
        }
        if self.is_selected {
            let check = niwoe_ui::effect::Symbol::Check;
            if let Some(check) = niwoe_ui::effect::symbol_icon(check, p.text, CHECK) {
                let end = Rect {
                    x: line.x + line.width,
                    width: CHECK as i32,
                    ..line
                };
                niwoe_ui::effect::paint_icon(canvas, &check, end, CHECK);
            }
        }
    }
}
