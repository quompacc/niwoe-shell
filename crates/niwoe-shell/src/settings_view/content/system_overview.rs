fn build_system_overview_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    let row_w = settings_group_inner_width(ctx.content_w);
    let values = ctx.system_info.rows().into_iter().map(|(label, value)| {
        (
            label.to_string(),
            if value.is_empty() || value == "—" {
                t!("Unavailable").into()
            } else {
                value.to_string()
            },
        )
    });
    let rows = vec![
        Box::new(AboutWordmark { width: row_w }) as Box<dyn Widget>,
        readonly_settings_rows(values, row_w, None, ctx.pal),
    ];
    build_settings_group_page(
        ctx.content_w,
        ctx.content_h,
        t!("Device information"),
        t!("Basic facts about this NIWOE installation."),
        Box::new(Container::column(SETTINGS_CHROME.option_gap, rows)),
    )
}

/// The wordmark NIWOE above the facts (DESIGN.md, "Marke"), in the brand
/// colours of the mode, at the start of the row.
struct AboutWordmark {
    width: i32,
}

impl Widget for AboutWordmark {
    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            size: UiSize {
                width: ui_length(self.width as f32),
                height: ui_length(SETTINGS_CHROME.about_wordmark_height as f32),
            },
            flex_shrink: 0.0,
            ..Default::default()
        }
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, _state: WidgetState) {
        let mark = niwoe_tokens::Brand::WORDMARK;
        let height = area.height as f32;
        let width = mark.ink_width() * height / mark.ink_height();
        let transform = niwoe_ui::brand::ink_transform(
            &mark,
            area.x as f32 + width / 2.0,
            area.y as f32 + height / 2.0,
            height,
        );
        let colors = niwoe_tokens::BrandColors::for_palette(theme.palette);
        niwoe_ui::brand::paint_mark(canvas, &mark, colors, transform);
    }
}
