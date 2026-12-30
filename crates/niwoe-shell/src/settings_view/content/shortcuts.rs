// The page "Shortcuts" (approved 20.12.2026): niri's key bindings as
// they are configured, a card per group, the keys as caps. Display only.

fn build_shortcuts_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    use crate::shortcuts::ShortcutList;
    let quiet = |title: &str, note: &str| {
        let row = FormRow::new(title, note.to_string(), None);
        build_form_page(ctx, vec![form_card(ctx, "", [row])])
    };
    match ctx.shortcuts {
        ShortcutList::Unread => quiet(t!("Reading shortcuts"), ""),
        ShortcutList::Failed(reason) => quiet(t!("The shortcuts could not be read"), reason),
        ShortcutList::Ready(list) if list.is_empty() => quiet(
            t!("No shortcuts"),
            t!("The niri configuration contains no shortcuts."),
        ),
        ShortcutList::Ready(list) => {
            let cards = list
                .chunk_by(|a, b| a.group == b.group)
                .map(|items| shortcut_card(ctx, items))
                .collect();
            build_form_page(ctx, cards)
        }
    }
}

fn shortcut_card(
    ctx: &SettingsContentContext<'_>,
    items: &[crate::shortcuts::Shortcut],
) -> FormCard {
    let width = settings_group_width(ctx.content_w);
    let rows = ShortcutRows {
        width,
        height: items.len() as i32 * niwoe_tokens::Keycap::DEFAULT.row_height
            + SETTINGS_CHROME.option_gap * 2,
        border: ctx.glass_border,
        items: items.to_vec(),
    };
    let height = rows.height;
    FormCard::holding(items[0].group.label(), vec![Box::new(rows)], height, width)
}

/// The shortcuts of a group: what they do on the left, the keys on the right.
struct ShortcutRows {
    width: i32,
    height: i32,
    border: Color,
    items: Vec<crate::shortcuts::Shortcut>,
}

impl Widget for ShortcutRows {
    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            flex_shrink: 0.0,
            size: UiSize {
                width: ui_length(self.width as f32),
                height: ui_length(self.height as f32),
            },
            ..Default::default()
        }
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, _state: WidgetState) {
        let k = niwoe_tokens::Keycap::DEFAULT;
        let pad = niwoe_tokens::Form::DEFAULT.row_pad;
        let body = Typography::DEFAULT.body_size as f32;
        let ink = crate::glass_kit::Ink::new((theme).palette, self.border);
        for (item, i) in self.items.iter().zip(0..) {
            let row = Rect {
                x: area.x + pad,
                y: area.y + SETTINGS_CHROME.option_gap + i * k.row_height,
                width: area.width - pad * 2,
                height: k.row_height,
            };
            crate::keycaps::draw(canvas, &item.keys, row.x + row.width, row, &ink);
            let room = row.width - crate::keycaps::width(&item.keys) - k.title_gap;
            let title = niwoe_ui::effect::truncate_to_fit(&item.title, room, body);
            crate::glass_kit::text_at(canvas, &title, row.x, row, body, ink.text);
        }
    }
}
