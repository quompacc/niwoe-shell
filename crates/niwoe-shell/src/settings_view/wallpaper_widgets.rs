struct WallpaperRow {
    index: usize,
    display_name: Box<str>,
    thumbnail: Option<std::sync::Arc<Pixmap>>,
    status: &'static str,
    is_selected: bool,
    row_width: i32,
}

impl Widget for WallpaperRow {
    fn id(&self) -> Option<&'static str> {
        WALLPAPER_WIDGET_IDS.get(self.index).copied()
    }
    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            size: UiSize {
                width: ui_length(self.row_width as f32),
                height: ui_length(SETTINGS_CHROME.wallpaper_row_height as f32),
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
        let color = match state {
            WidgetState::Idle => base,
            WidgetState::Hovered => Interaction::DEFAULT.hover(base),
            WidgetState::Pressed => Interaction::DEFAULT.pressed(base),
        };
        if let Some(path) = rounded_rect_path(area, theme.radius.sm) {
            paint_fill(canvas, &path, color);
            paint_border(
                canvas,
                &path,
                theme.palette.border_subtle(),
                niwoe_tokens::Controls::BORDER as f32,
            );
        }
        let c = SETTINGS_CHROME;
        let thumbnail = Rect {
            x: area.x + c.option_gap,
            y: area.y + (area.height - c.wallpaper_thumbnail_height as i32) / 2,
            width: c.wallpaper_thumbnail_width as i32,
            height: c.wallpaper_thumbnail_height as i32,
        };
        if let Some(image) = &self.thumbnail {
            niwoe_ui::effect::paint_image_contain(canvas, image, thumbnail);
        } else if let Some(path) = rounded_rect_path(thumbnail, theme.radius.sm) {
            paint_fill(canvas, &path, theme.palette.surface_alt);
        }
        let x = thumbnail.x + thumbnail.width + c.group_gap;
        niwoe_ui::effect::paint_text_pair(
            canvas,
            Rect {
                x,
                y: area.y,
                width: (area.x + area.width - c.option_gap - x).max(0),
                height: area.height,
            },
            &self.display_name,
            self.status,
            theme.palette.text,
            theme.palette.text_dim,
        );
    }
}

struct SettingsPageLabel {
    label: String,
    width: i32,
}
impl Widget for SettingsPageLabel {
    fn style(&self) -> WidgetStyle {
        niwoe_ui::widget::Component::new(
            niwoe_ui::widget::ComponentKind::Text,
            &self.label,
            self.width,
        )
        .style()
    }
    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        niwoe_ui::widget::Component::new(
            niwoe_ui::widget::ComponentKind::Text,
            &self.label,
            self.width,
        )
        .paint(area, canvas, theme, state);
    }
}

pub(crate) fn wallpaper_visible_indices(entries: &[WallpaperEntry], query: &str) -> Vec<usize> {
    let query = query.trim().to_lowercase();
    let hit = !query.is_empty()
        && entries
            .iter()
            .any(|entry| entry.display_name.to_lowercase().contains(&query));
    entries
        .iter()
        .enumerate()
        .take(WALLPAPER_WIDGET_IDS.len())
        .filter(|(_, entry)| !hit || entry.display_name.to_lowercase().contains(&query))
        .map(|(index, _)| index)
        .collect()
}
