//! Settings -> Darstellung: themes, wallpapers and cursors to choose from, and
//! the current choice.

pub(crate) struct Appearance {
    pub(crate) themes: Vec<String>,
    pub(crate) theme_name: String,
    /// High contrast and the size of text, for programs too.
    pub(crate) access: niwoe_config::Access,
    pub(crate) clock: niwoe_config::ClockStyle,
    pub(crate) wallpapers: Vec<niwoe_config::WallpaperEntry>,
    pub(crate) wallpaper_thumbnails: Vec<crate::settings_refresh::wallpaper::WallpaperPreview>,
    pub(crate) wallpaper_picker_rx: Option<std::sync::mpsc::Receiver<String>>,
    pub(crate) wallpaper_path: Option<String>,
    pub(crate) wallpaper_mode: niwoe_config::WallpaperMode,
    /// The login shows the own wallpaper too (`crate::login_look`).
    pub(crate) wallpaper_on_login: bool,
    pub(crate) cursor_size: u32,
    pub(crate) cursor_previews: crate::cursor::preview::CursorPreviews,
    pub(crate) cursor_themes: Vec<String>,
    pub(crate) cursor_theme: String,
}
