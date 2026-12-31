mod manager;
mod types;

pub use manager::{Theme, ThemeManager};
pub use types::{
    Color, Cursor, Decorations, Fonts, Icons, SurfaceTreatment, ThemeColors, ThemeConfig,
    ThemeError, ThemeSurface, Wallpaper, WallpaperMode,
};

/// What the colour world at this place in `niwoe_tokens::World::ALL` is
/// called.
pub fn world_name(world: usize) -> &'static str {
    use niwoe_i18n::t;
    match world {
        1 => t!("Mocha"),
        2 => "Tokyo Night",
        3 => t!("Forest"),
        4 => t!("Dusk"),
        _ => "NIWOE",
    }
}
