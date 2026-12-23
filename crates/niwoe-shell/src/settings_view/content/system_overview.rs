fn build_system_overview_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    let facts = ctx.system_info.rows().into_iter().map(|(label, value)| {
        let known = !value.is_empty() && value != "—";
        fact_row(label, if known { value } else { t!("Unavailable") })
    });
    let form = niwoe_tokens::Form::DEFAULT;
    let mark = AboutWordmark {
        width: settings_group_width(ctx.content_w),
        pad: form.row_pad,
    };
    let height = SETTINGS_CHROME.about_wordmark_height + form.row_pad * 2;
    let card = form_card(ctx, "", facts).below(Box::new(mark), height);
    build_form_page(ctx, vec![card])
}

/// The wordmark NIWOE above the facts (DESIGN.md, "Marke"), in the brand
/// colours of the mode, at the start of the row.
struct AboutWordmark {
    width: i32,
    /// Free on every side.
    pad: i32,
}

impl Widget for AboutWordmark {
    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            size: UiSize {
                width: ui_length(self.width as f32),
                height: ui_length((SETTINGS_CHROME.about_wordmark_height + self.pad * 2) as f32),
            },
            flex_shrink: 0.0,
            ..Default::default()
        }
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, _state: WidgetState) {
        let mark = niwoe_tokens::Brand::WORDMARK;
        let height = (area.height - self.pad * 2) as f32;
        let width = mark.ink_width() * height / mark.ink_height();
        let transform = niwoe_ui::brand::ink_transform(
            &mark,
            (area.x + self.pad) as f32 + width / 2.0,
            (area.y + self.pad) as f32 + height / 2.0,
            height,
        );
        let colors = niwoe_tokens::BrandColors::for_palette(theme.palette);
        niwoe_ui::brand::paint_mark(canvas, &mark, colors, transform);
    }
}
