fn settings_theme_from_config(config: &ThemeConfig) -> Theme {
    crate::glass_kit::glass_theme(config)
}

/// The page head of the wide Hub (Round 6 draft): "‹ Hub" and the Hub's
/// search pill, then the page's place and its title. Typing anywhere
/// searches the page's area (the settings, or the store).
pub(crate) struct SettingsHeader {
    width: i32,
    place: Box<str>,
    title: Box<str>,
    query: Box<str>,
    placeholder: &'static str,
    border: Color,
    children: Vec<Box<dyn Widget>>,
}

impl SettingsHeader {
    fn new(width: i32, place: &'static str, title: &'static str, query: &str, border: Color) -> Self {
        Self::with_search(width, (place, title), (query, t!("Search settings")), border)
    }

    pub(crate) fn with_search(
        width: i32,
        (place, title): (&str, &str),
        (query, placeholder): (&str, &'static str),
        border: Color,
    ) -> Self {
        Self {
            width,
            place: place.into(),
            title: title.into(),
            query: query.into(),
            placeholder,
            border,
            children: vec![Box::new(HubBackButton { border })],
        }
    }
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
        let ink = crate::glass_kit::Ink::with_border(theme, self.border);
        crate::glass_kit::page_head(
            canvas,
            area,
            (&self.place, &self.title),
            (&self.query, self.placeholder),
            &ink,
        );
    }

    fn children(&self) -> &[Box<dyn Widget>] {
        &self.children
    }
}

/// "‹ Hub": back to the Hub's start page, in the search pill's style.
struct HubBackButton {
    border: Color,
}

impl Widget for HubBackButton {
    fn id(&self) -> Option<&'static str> {
        Some("show-tile-view")
    }

    fn style(&self) -> WidgetStyle {
        let c = SETTINGS_CHROME;
        WidgetStyle {
            position: niwoe_ui::Position::Absolute,
            inset: TaffyRect {
                left: ui_length(c.header_pad as f32),
                top: ui_length(c.header_pad as f32),
                ..WidgetStyle::default().inset
            },
            size: UiSize {
                width: ui_length(c.back_width as f32),
                height: ui_length(c.search_height as f32),
            },
            ..Default::default()
        }
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        let ink = crate::glass_kit::Ink::with_border(theme, self.border);
        crate::glass_kit::back_button(canvas, area, &ink, state != WidgetState::Idle);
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
        SettingsCategory::Theme => {
            available_themes
                .iter()
                .any(|theme| theme.to_lowercase().contains(query))
                || available_wallpapers
                    .iter()
                    .any(|wallpaper| wallpaper.display_name.to_lowercase().contains(query))
        }
        _ => false,
    }
}
