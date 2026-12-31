mod access;
mod clock;
mod desktop_layout;
mod display_use;
pub use access::Access;
pub use clock::{ClockStyle, PanelDate};
pub use desktop_layout::DesktopLayout;
pub use display_use::DisplayUse;
pub use niwoe_sys::atomic_file;
pub mod config;
pub mod environment;
pub mod migration;
pub mod output;
pub mod panel_preferences;
pub mod profile;
pub mod theme;
mod weather;

pub use config::{
    config_directory, data_directory, BoundPrograms, CursorConfig, GeneralConfig, InputConfig,
    NiwoeConfig, PanelConfig, PinnedAppConfig, WallpaperConfig, WallpaperEntry, WorkspaceConfig,
    DEFAULT_CURSOR_THEME, FALLBACK_CURSOR_THEME, PACKAGED_CURSOR_THEME,
};
pub use output::{OutputEntry, OutputModeConfig, OutputPositionConfig};
pub use weather::{Weather, WeatherPlace};
/// Upper bound of workspaces the shell tracks per session. niri creates
/// workspaces dynamically; the shell keeps fixed-size per-workspace tables.
pub const MAX_WORKSPACES: usize = 64;

pub use theme::{
    world_name, Color, Cursor, Decorations, Fonts, Icons, SurfaceTreatment, Theme, ThemeColors,
    ThemeConfig, ThemeError, ThemeManager, ThemeSurface, Wallpaper, WallpaperMode,
};
