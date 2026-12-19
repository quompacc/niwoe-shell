/// The settings draw on the Hub's glass: their surfaces are the Hub's
/// see-through fill and their rims the glass rim, so every control looks
/// like the Hub's tiles (Round 6 draft).
fn settings_theme_from_config(config: &ThemeConfig) -> Theme {
    let mut theme = theme_from_config(config);
    let ink = crate::glass_kit::Ink::new(&theme, config);
    theme.palette.surface = ink.fill;
    theme.palette.surface_alt = ink.fill;
    theme.palette.border = ink.border;
    theme
}

/// The page head of the wide Hub (Round 6 draft): "‹ Hub" and the Hub's
/// search pill, then the page's place and its title. Typing anywhere
/// searches the settings.
struct SettingsHeader {
    width: i32,
    place: &'static str,
    title: &'static str,
    query: Box<str>,
    border: Color,
    children: Vec<Box<dyn Widget>>,
}

impl SettingsHeader {
    fn new(width: i32, place: &'static str, title: &'static str, query: &str, border: Color) -> Self {
        Self {
            width,
            place,
            title,
            query: query.into(),
            border,
            children: vec![Box::new(HubBackButton { border })],
        }
    }

    fn back_rect(area: Rect) -> Rect {
        let c = SETTINGS_CHROME;
        Rect {
            x: area.x + c.header_pad,
            y: area.y + c.header_pad,
            width: c.back_width,
            height: c.search_height,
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
        let c = SETTINGS_CHROME;
        let gap = niwoe_tokens::Spacing::DEFAULT.md;
        let back = Self::back_rect(area);
        let pill = Rect {
            x: back.x + back.width + gap,
            width: area.x + area.width - c.header_pad - (back.x + back.width + gap),
            ..back
        };
        let ink = crate::glass_kit::Ink::with_border(theme, self.border);
        let hint = if self.query.is_empty() {
            "Esc zurück zum Hub"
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
        let caption = Typography::DEFAULT.caption_size as i32;
        let place = Rect {
            x: back.x,
            y: back.y + back.height + c.header_gap,
            width: area.width - 2 * c.header_pad,
            height: caption + niwoe_tokens::Spacing::DEFAULT.xs,
        };
        crate::glass_kit::text_at(
            canvas,
            self.place,
            place.x,
            place,
            caption as f32,
            theme.palette.text_dim,
        );
        let title = Rect {
            y: place.y + place.height,
            height: c.heading_height,
            ..place
        };
        let size = Typography::DEFAULT.display_size as f32;
        crate::glass_kit::text_at(canvas, self.title, title.x, title, size, theme.palette.text);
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
        let radius = area.height / 2;
        let fill = if state == WidgetState::Idle {
            ink.fill
        } else {
            ink.selected
        };
        crate::glass_kit::fill(canvas, area, fill, radius);
        crate::glass_kit::outline(canvas, area, ink.border, radius, niwoe_tokens::Controls::BORDER as f32);
        let icon = niwoe_tokens::Controls::SYMBOL_SIZE as i32;
        let pad = niwoe_tokens::Spacing::DEFAULT.md;
        crate::glass_kit::draw_symbol(
            canvas,
            niwoe_ui::effect::Symbol::ChevronLeft,
            area.x + pad,
            area.y + (area.height - icon) / 2,
            icon,
            ink.text,
        );
        crate::glass_kit::text_at(
            canvas,
            "Hub",
            area.x + pad + icon + niwoe_tokens::Spacing::DEFAULT.xs,
            area,
            Typography::DEFAULT.body_size as f32,
            ink.text,
        );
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
