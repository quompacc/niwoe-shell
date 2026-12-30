//! The look the user chose: mode, text size, font and icons.

use niwoe_scene::Style;

pub struct Look {
    pub style: Style,
    pub text_percent: u32,
    /// The theme file's words for the font and the icons.
    pub font: String,
    pub icons: String,
}

impl Look {
    /// From NIWOE's settings, as they are now.
    pub fn load() -> Look {
        let config = niwoe_config::NiwoeConfig::load();
        config.apply();
        let access = config.general.access;
        let mut themes = niwoe_config::ThemeManager::new().for_access(access);
        let name = match config.general.theme.trim() {
            "" => "dark",
            name => name,
        };
        if let Err(e) = themes.set_theme(name) {
            tracing::warn!(theme = name, "{e}");
        }
        let theme = &themes.current().config;
        niwoe_scene::fonts::load(&theme.fonts.ui);
        Look {
            style: Style::from_theme(theme),
            text_percent: theme.fonts.text_percent,
            font: theme.fonts.ui.clone(),
            icons: theme.icons.theme.clone(),
        }
    }
}
