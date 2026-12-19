//! Settings -> Darstellung: themes, wallpapers and cursors to choose from, and
//! the current choice.

pub(crate) struct Appearance {
    pub(crate) themes: Vec<String>,
    pub(crate) theme_name: String,
    pub(crate) wallpapers: Vec<niwoe_config::WallpaperEntry>,
    pub(crate) wallpaper_thumbnails: Vec<crate::settings_refresh::wallpaper::WallpaperPreview>,
    pub(crate) wallpaper_page: usize,
    pub(crate) wallpaper_picker_rx: Option<std::sync::mpsc::Receiver<String>>,
    pub(crate) wallpaper_path: Option<String>,
    pub(crate) wallpaper_mode: niwoe_config::WallpaperMode,
    pub(crate) cursor_size: u32,
    pub(crate) cursor_previews: crate::cursor::preview::CursorPreviews,
    pub(crate) cursor_themes: Vec<String>,
    pub(crate) cursor_theme: String,
}
