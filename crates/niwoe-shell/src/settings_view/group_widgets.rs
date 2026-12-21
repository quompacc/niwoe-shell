struct SettingsGroupPanel {
    width: i32,
    height: i32,
    children: Vec<Box<dyn Widget>>,
}

fn settings_group_width(content_width: u32) -> i32 {
    content_width as i32 - SETTINGS_CHROME.content_pad * 2
}

fn settings_group_inner_width(content_width: u32) -> i32 {
    settings_group_width(content_width) - SETTINGS_CHROME.group_pad * 2
}

/// Every page's card has the same height: the whole page body, with the
/// same distance to the bottom edge as to the sides. Its size never follows
/// the amount of content.
fn settings_group_height(content_height: u32) -> i32 {
    (content_height as i32 - SETTINGS_CHROME.content_pad).max(0)
}

fn settings_group_body_height(content_height: u32) -> u32 {
    (settings_group_height(content_height)
        - SETTINGS_CHROME.group_pad * 2
        - SETTINGS_CHROME.group_heading_height
        - SETTINGS_CHROME.group_gap)
        .max(0) as u32
}

/// Rows of `row_height`, separated by the option gap, that fit into a settings
/// group once `reserved` pixels of fixed content are taken. At least one.
fn settings_group_rows(content_height: u32, reserved: i32, row_height: i32) -> usize {
    let gap = SETTINGS_CHROME.option_gap as u32;
    let free = settings_group_body_height(content_height).saturating_sub(reserved as u32);
    ((free + gap) / (row_height as u32 + gap)).max(1) as usize
}

fn build_settings_group_page(
    content_width: u32,
    content_height: u32,
    title: &'static str,
    description: impl Into<std::borrow::Cow<'static, str>>,
    body: Box<dyn Widget>,
) -> Box<dyn Widget> {
    build_settings_group_page_with_links(
        content_width,
        content_height,
        (title, description.into()),
        Vec::new(),
        body,
    )
}

/// A group page whose heading has links on the right ("Alle Dateitypen
/// einzeln ›").
fn build_settings_group_page_with_links(
    content_width: u32,
    content_height: u32,
    (title, description): (&'static str, std::borrow::Cow<'static, str>),
    links: Vec<niwoe_ui::widget::collection::ActionButton>,
    body: Box<dyn Widget>,
) -> Box<dyn Widget> {
    let group_width = settings_group_width(content_width);
    let inner_width = settings_group_inner_width(content_width);
    let gap = niwoe_tokens::Spacing::DEFAULT.sm;
    let links_width: i32 = links.iter().map(|link| link.width() + gap).sum();
    let heading = Box::new(SettingsGroupHeading {
        width: inner_width - links_width,
        title,
        description,
    }) as Box<dyn Widget>;
    let heading = if links.is_empty() {
        heading
    } else {
        let links = links
            .into_iter()
            .map(|link| Box::new(link) as Box<dyn Widget>)
            .collect();
        Box::new(Container::row(
            gap,
            vec![heading, Box::new(Container::row(gap, links))],
        ))
    };
    let group = Box::new(SettingsGroupPanel {
        width: group_width,
        height: settings_group_height(content_height),
        children: vec![heading, body],
    }) as Box<dyn Widget>;
    Box::new(Container::top_viewport(
        content_width,
        content_height,
        0,
        SETTINGS_CHROME.content_pad,
        0,
        vec![group],
    ))
}

impl Widget for SettingsGroupPanel {
    fn style(&self) -> WidgetStyle {
        let mut style = WidgetStyle {
            flex_direction: FlexDirection::Column,
            gap: UiSize {
                width: ui_length(0.0_f32),
                height: ui_length(SETTINGS_CHROME.group_gap as f32),
            },
            padding: TaffyRect {
                left: ui_length(SETTINGS_CHROME.group_pad as f32),
                right: ui_length(SETTINGS_CHROME.group_pad as f32),
                top: ui_length(SETTINGS_CHROME.group_pad as f32),
                bottom: ui_length(SETTINGS_CHROME.group_pad as f32),
            },
            ..Default::default()
        };
        style.size.width = ui_length(self.width as f32);
        if self.height > 0 {
            style.size.height = ui_length(self.height as f32);
        }
        style
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, _state: WidgetState) {
        if let Some(path) = rounded_rect_path(area, theme.radius.lg) {
            paint_fill(canvas, &path, theme.palette.surface_alt);
            paint_border(canvas, &path, theme.palette.border, 1.0);
        }
    }

    fn children(&self) -> &[Box<dyn Widget>] {
        &self.children
    }
}

/// A group's head in the Hub's style: its name as a small all-caps
/// heading, a dim line of explanation below.
struct SettingsGroupHeading {
    width: i32,
    title: &'static str,
    description: std::borrow::Cow<'static, str>,
}

impl Widget for SettingsGroupHeading {
    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            size: UiSize {
                width: ui_length(self.width as f32),
                height: ui_length(SETTINGS_CHROME.group_heading_height as f32),
            },
            ..Default::default()
        }
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, _state: WidgetState) {
        let caption = Typography::DEFAULT.caption_size;
        let mut title = [0u8; 64];
        paint_text(
            canvas,
            crate::glass_kit::upper(self.title, &mut title),
            area.x,
            area.y + caption as i32,
            caption as f32,
            theme.palette.text_dim,
        );
        paint_text(
            canvas,
            &self.description,
            area.x,
            area.y + SETTINGS_CHROME.group_heading_height - niwoe_tokens::Spacing::DEFAULT.sm,
            Typography::DEFAULT.caption_size as f32,
            theme.palette.text_dim,
        );
    }
}

struct ThemeOption {
    index: usize,
    name: Box<str>,
    preview_is_light: bool,
    is_selected: bool,
    accent: Color,
    width: i32,
}

impl Widget for ThemeOption {
    fn id(&self) -> Option<&'static str> {
        THEME_WIDGET_IDS.get(self.index).copied()
    }

    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            size: UiSize {
                width: ui_length(self.width as f32),
                height: ui_length(SETTINGS_CHROME.theme_option_height as f32),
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
        let bg = match state {
            WidgetState::Idle => base,
            WidgetState::Hovered => Interaction::DEFAULT.hover(base),
            WidgetState::Pressed => Interaction::DEFAULT.pressed(base),
        };
        if let Some(path) = rounded_rect_path(area, theme.radius.md) {
            paint_fill(canvas, &path, bg);
            paint_border(
                canvas,
                &path,
                if self.is_selected {
                    self.accent
                } else {
                    theme.palette.border
                },
                1.0,
            );
        }

        let preview = if self.preview_is_light {
            niwoe_tokens::Palette::LIGHT
        } else {
            niwoe_tokens::Palette::DARK
        };
        let preview_area = Rect {
            x: area.x + SETTINGS_CHROME.group_pad,
            y: area.y + (area.height - SETTINGS_CHROME.theme_preview_height) / 2,
            width: SETTINGS_CHROME.theme_preview_width,
            height: SETTINGS_CHROME.theme_preview_height,
        };
        if let Some(path) = rounded_rect_path(preview_area, theme.radius.sm) {
            paint_fill(canvas, &path, preview.background);
            paint_border(canvas, &path, preview.border, 1.0);
        }
        let nav = Rect {
            x: preview_area.x,
            y: preview_area.y,
            width: SETTINGS_CHROME.group_gap,
            height: preview_area.height,
        };
        if let Some(path) = rounded_rect_path(nav, theme.radius.sm) {
            paint_fill(canvas, &path, preview.surface_alt);
        }
        let header = Rect {
            x: preview_area.x + SETTINGS_CHROME.group_gap,
            y: preview_area.y,
            width: preview_area.width - SETTINGS_CHROME.group_gap,
            height: SETTINGS_CHROME.group_gap,
        };
        if let Some(path) = rounded_rect_path(header, 0) {
            paint_fill(canvas, &path, preview.surface_alt);
        }
        paint_text(
            canvas,
            &self.name,
            preview_area.x + preview_area.width + SETTINGS_CHROME.group_gap,
            area.y + (area.height + Typography::DEFAULT.body_size as i32) / 2,
            Typography::DEFAULT.body_size as f32,
            theme.palette.text,
        );
    }
}
