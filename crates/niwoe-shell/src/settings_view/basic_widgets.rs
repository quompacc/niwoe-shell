fn settings_theme_from_config(config: &ThemeConfig) -> Theme {
    theme_from_config(config)
}

/// The page head (Round 5 draft): the search pill across the page, the
/// page's title below it. Typing anywhere in the settings searches.
struct SettingsHeader {
    width: i32,
    title: &'static str,
    query: Box<str>,
    border: Color,
}

impl Widget for SettingsHeader {
    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            flex_shrink: 0.0,
            size: UiSize {
                width: ui_length(self.width as f32),
                height: ui_length(SETTINGS_CHROME.header_height as f32),
            },
            ..Default::default()
        }
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, _state: WidgetState) {
        let c = SETTINGS_CHROME;
        let top = niwoe_tokens::Spacing::DEFAULT.xl;
        let pill = Rect {
            x: area.x + c.header_pad,
            y: area.y + top,
            width: area.width - 2 * c.header_pad,
            height: c.search_height,
        };
        let ink = crate::glass_kit::Ink::with_border(theme, self.border);
        let hint = if self.query.is_empty() {
            "Esc schließt"
        } else {
            "Esc leert"
        };
        crate::glass_kit::search_pill(
            canvas,
            pill,
            &ink,
            &self.query,
            "Einstellungen suchen",
            hint,
        );
        let size = Typography::DEFAULT.display_size as f32;
        let line = Rect {
            y: pill.y + pill.height + c.header_gap,
            height: c.heading_height,
            ..pill
        };
        crate::glass_kit::text_at(canvas, self.title, line.x, line, size, theme.palette.text);
    }
}

/// Small dim all-caps group label inside the sidebar (e.g. "DARSTELLUNG").
struct SidebarSectionLabel {
    text: &'static str,
    width: i32,
    pad_top: i32,
}

impl Widget for SidebarSectionLabel {
    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            size: UiSize {
                width: ui_length(self.width as f32),
                height: ui_length((self.pad_top + SETTINGS_CHROME.sidebar_section_height) as f32),
            },
            ..Default::default()
        }
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, _state: WidgetState) {
        paint_text(
            canvas,
            self.text,
            area.x + 16,
            area.y + area.height - 5,
            Typography::DEFAULT.caption_size as f32,
            theme.palette.text_dim,
        );
    }
}

fn settings_category_matches(
    cat: SettingsCategory,
    query: &str,
    available_themes: &[String],
    available_wallpapers: &[WallpaperEntry],
) -> bool {
    if query.is_empty()
        || cat.label().to_lowercase().contains(query)
        || cat.search_keywords().iter().any(|kw| kw.contains(query))
    {
        return true;
    }
    match cat {
        SettingsCategory::Theme => available_themes
            .iter()
            .any(|theme| theme.to_lowercase().contains(query)),
        SettingsCategory::Wallpaper => available_wallpapers
            .iter()
            .any(|wallpaper| wallpaper.display_name.to_lowercase().contains(query)),
        _ => false,
    }
}
