mod color;
mod colors;
mod config;
mod error;

pub use color::Color;
pub use colors::ThemeColors;
pub use config::{
    Cursor, Decorations, Fonts, Icons, SurfaceTreatment, ThemeConfig, ThemeSurface, Wallpaper,
    WallpaperMode,
};
pub use error::ThemeError;
