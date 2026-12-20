// The page "Tastenkürzel" (approved 20.12.2026): niri's key bindings as
// they are configured, in groups, the keys as caps. Display only. Long
// lists are paged like the other lists; a group cut by a column or page
// repeats its heading.

/// Columns per page, their width and their height for a page body.
fn shortcut_geometry(content_w: u32, content_h: u32) -> (usize, i32, i32) {
    let k = niwoe_tokens::Keycap::DEFAULT;
    let inner = settings_group_inner_width(content_w);
    let columns = if (inner - k.column_gap) / 2 >= k.column_min_width {
        2
    } else {
        1
    };
    let width = (inner - (columns as i32 - 1) * k.column_gap) / columns as i32;
    let height = settings_group_body_height(content_h) as i32
        - niwoe_tokens::Controls::MIN_HEIGHT
        - SETTINGS_CHROME.option_gap;
    (columns, width, height.max(0))
}

/// The shortcuts of each column, filled top to bottom.
fn shortcut_columns(list: &[crate::shortcuts::Shortcut], height: i32) -> Vec<std::ops::Range<usize>> {
    let k = niwoe_tokens::Keycap::DEFAULT;
    let mut columns = Vec::new();
    let mut start = 0;
    while start < list.len() {
        let (mut y, mut end) = (0, start);
        while end < list.len() {
            let heading = end == start || list[end].group != list[end - 1].group;
            let need = k.row_height + if heading { k.heading_height } else { 0 };
            if y + need > height && end > start {
                break;
            }
            y += need;
            end += 1;
        }
        columns.push(start..end);
        start = end;
    }
    columns
}

/// Pages of the shortcut list on a page body of this size (at least one).
pub(crate) fn shortcut_page_count(
    list: &[crate::shortcuts::Shortcut],
    content_w: u32,
    content_h: u32,
) -> usize {
    let (columns, _, height) = shortcut_geometry(content_w, content_h);
    shortcut_columns(list, height).len().div_ceil(columns).max(1)
}

fn build_shortcuts_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    use crate::shortcuts::ShortcutList;
    let row_w = settings_group_inner_width(ctx.content_w);
    let quiet = |title: &str, detail: &str| {
        settings_text_row(title, detail, row_w, None, false, None, None, ctx.pal)
    };
    let body: Box<dyn Widget> = match ctx.shortcuts {
        ShortcutList::Unread => quiet(
            "Tastenkürzel werden gelesen",
            "Die niri-Konfiguration wird gelesen.",
        ),
        ShortcutList::Failed(reason) => {
            quiet("Die Tastenkürzel konnten nicht gelesen werden", reason)
        }
        ShortcutList::Ready(list) if list.is_empty() => quiet(
            "Keine Tastenkürzel",
            "In der niri-Konfiguration sind keine Tastenkürzel eingetragen.",
        ),
        ShortcutList::Ready(list) => shortcut_pages(ctx, list, row_w),
    };
    build_settings_group_page(
        ctx.content_w,
        ctx.content_h,
        "Geltende Tastenkürzel",
        "Aus der niri-Konfiguration dieser Sitzung, nur zur Ansicht.",
        body,
    )
}

fn shortcut_pages(
    ctx: &SettingsContentContext<'_>,
    list: &[crate::shortcuts::Shortcut],
    row_w: i32,
) -> Box<dyn Widget> {
    let k = niwoe_tokens::Keycap::DEFAULT;
    let (per_page, width, height) = shortcut_geometry(ctx.content_w, ctx.content_h);
    let columns = shortcut_columns(list, height);
    let pages = columns.len().div_ceil(per_page).max(1);
    let page = ctx.provider_page.min(pages - 1);
    let shown: Vec<Box<dyn Widget>> = columns
        .into_iter()
        .skip(page * per_page)
        .take(per_page)
        .map(|range| {
            Box::new(ShortcutColumn {
                width,
                height,
                border: ctx.glass_border,
                items: list[range].to_vec(),
            }) as Box<dyn Widget>
        })
        .collect();
    let mut rows: Vec<Box<dyn Widget>> = vec![Box::new(Container::row(k.column_gap, shown))];
    let label = provider_count_label(list.len(), list.len(), "Tastenkürzel");
    if let Some(navigation) = provider_navigation(row_w, page, 1, pages, label) {
        rows.push(navigation);
    }
    Box::new(Container::column(SETTINGS_CHROME.option_gap, rows))
}

/// One column of the page: group headings, then a row per shortcut with
/// its title on the left and its keys on the right.
struct ShortcutColumn {
    width: i32,
    height: i32,
    border: Color,
    items: Vec<crate::shortcuts::Shortcut>,
}

impl Widget for ShortcutColumn {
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
        let label_h = niwoe_tokens::Hub::DEFAULT.label_height;
        let body = Typography::DEFAULT.body_size as f32;
        let ink = crate::glass_kit::Ink::with_border(theme, self.border);
        let mut y = area.y;
        for (i, item) in self.items.iter().enumerate() {
            if i == 0 || item.group != self.items[i - 1].group {
                let heading = Rect {
                    x: area.x,
                    y: y + k.heading_height - label_h,
                    width: area.width,
                    height: label_h,
                };
                crate::glass_kit::section_label(canvas, heading, item.group.label(), &ink);
                y += k.heading_height;
            }
            let row = Rect {
                x: area.x,
                y,
                width: area.width,
                height: k.row_height,
            };
            let right = area.x + area.width;
            crate::keycaps::draw(canvas, &item.keys, right, row, &ink);
            let room = area.width - crate::keycaps::width(&item.keys) - k.title_gap;
            let title = niwoe_ui::effect::truncate_to_fit(&item.title, room, body);
            crate::glass_kit::text_at(canvas, &title, area.x, row, body, ink.text);
            y += k.row_height;
        }
    }
}
