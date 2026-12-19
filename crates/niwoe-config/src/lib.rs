pub mod config;
pub mod environment;
pub mod keybind;
pub mod migration;
pub mod output;
pub mod panel_preferences;
pub mod theme;

pub use config::{
    config_directory, CursorConfig, GeneralConfig, InputConfig, NiwoeConfig, PanelConfig,
    PinnedAppConfig, WallpaperConfig, WallpaperEntry,
};
pub use keybind::{Action, Keybind, KeybindConfig, Modifiers, SplitDir};
pub use output::{OutputEntry, OutputModeConfig, OutputPositionConfig};
/// Upper bound of workspaces the shell tracks per session. niri creates
/// workspaces dynamically; the shell keeps fixed-size per-workspace tables.
pub const MAX_WORKSPACES: usize = 64;

pub use theme::{
    Color, Cursor, Decorations, Fonts, Icons, SurfaceTreatment, Theme, ThemeColors, ThemeConfig,
    ThemeError, ThemeManager, ThemeSurface, Wallpaper, WallpaperMode,
};
