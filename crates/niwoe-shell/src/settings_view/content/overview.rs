/// All pages by their groups, or those of one group: where the steps in
/// the head lead.
fn build_overview_content(ctx: &SettingsContentContext<'_>, group: Option<u8>) -> Box<dyn Widget> {
    use crate::control_center as cc;
    let s = SETTINGS_CHROME;
    let width = settings_group_width(ctx.content_w);
    let columns = (width / s.overview_width).max(1) as usize;
    let cards = cc::GROUPS
        .iter()
        .enumerate()
        .filter(|(i, _)| group.is_none_or(|group| usize::from(group) == *i))
        .filter_map(|(_, (heading, _, pages))| {
            let shown = pages.iter().filter(|page| page.available());
            let mut items: Vec<_> = shown
                .map(|page| Box::new(PageLink(Some(*page))) as Box<dyn Widget>)
                .collect();
            // Free places, so that every card has the same columns.
            while items.len() % columns != 0 {
                items.push(Box::new(PageLink(None)));
            }
            // One group alone is named in the head.
            let heading = match group {
                None => niwoe_i18n::tr(heading),
                Some(_) => "",
            };
            let size = (columns, s.overview_height);
            let gap = s.display_control_gap;
            (!items.is_empty()).then(|| FormCard::grid(heading, items, size, gap, width))
        })
        .collect();
    build_form_page(ctx, cards)
}

/// A page to be opened: its sign and its name; or a free place.
struct PageLink(Option<crate::control_center::Page>);

impl Widget for PageLink {
    fn id(&self) -> Option<&'static str> {
        self.0?.link_id()
    }

    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            flex_grow: 1.0,
            flex_basis: ui_length(0.0_f32),
            size: UiSize {
                height: ui_length(SETTINGS_CHROME.overview_height as f32),
                ..WidgetStyle::default().size
            },
            ..Default::default()
        }
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        let Some(page) = self.0 else {
            return;
        };
        let c = niwoe_tokens::ControlCenter::DEFAULT;
        let p = theme.palette;
        if let Some(color) = crate::glass_kit::state_fill(p, false, state) {
            crate::glass_kit::fill(canvas, area, color, c.nav_item_radius);
        }
        let size = niwoe_tokens::Controls::SYMBOL_SIZE as i32;
        let x = area.x + niwoe_tokens::Form::DEFAULT.row_pad;
        let y = area.y + (area.height - size) / 2;
        crate::glass_kit::draw_symbol(canvas, page.icon(), x, y, size, p.accent);
        let x = x + size + c.nav_item_pad;
        let room = (area.x + area.width - x - c.nav_item_pad).max(0);
        let label = niwoe_ui::effect::truncate_to_fit(page.label(), room, TEXT);
        crate::glass_kit::text_at(canvas, &label, x, area, TEXT, p.text);
    }
}
