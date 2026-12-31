use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use serde::Deserialize;

use crate::{
    output::{OutputEntry, OutputToml},
    theme::{Wallpaper, WallpaperMode},
    Access, ClockStyle, DesktopLayout, DisplayUse, PanelDate, Weather, WeatherPlace,
};
use tracing::{info, warn};

#[derive(Debug, Clone)]
pub struct GeneralConfig {
    pub theme: String,
    /// Screen blank timeout in seconds. None = disabled.
    pub idle_timeout_secs: Option<u64>,
    /// Lock the session when the idle timeout powers the monitors off.
    pub lock_on_idle: bool,
    /// Suspend the computer after so many seconds without input. None = never.
    pub suspend_after_secs: Option<u64>,
    /// Show the user's own wallpaper (blurred) on the login screen too.
    /// Off by default: the copy is readable by every local user.
    pub wallpaper_on_login: bool,
    /// Keep what was copied, in memory, for the clipboard history.
    pub clipboard_history: bool,
    /// "de" or "en"; `None` follows the system's locale.
    pub language: Option<String>,
    /// High contrast and larger text.
    pub access: Access,
    pub layout: DesktopLayout,
    /// Under NIWOE's own compositor: windows stand side by side at first,
    /// instead of lying free. niri has `DesktopLayout::Compact` for that.
    pub side_by_side: bool,
    pub displays: DisplayUse,
    pub clock: ClockStyle,
    pub weather: Weather,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            theme: "dark".to_string(),
            idle_timeout_secs: Some(300),
            lock_on_idle: true,
            suspend_after_secs: None,
            wallpaper_on_login: false,
            clipboard_history: true,
            language: None,
            access: Access::default(),
            layout: DesktopLayout::default(),
            side_by_side: false,
            displays: DisplayUse::default(),
            clock: ClockStyle::default(),
            weather: Weather::default(),
        }
    }
}

/// NIWOE's cursor: KDE Breeze, the classic dark set (user's decision of
/// 20.12.2026), in both modes.
pub const DEFAULT_CURSOR_THEME: &str = "breeze_cursors";

/// The same cursor from NIWOE's own package (niwoe-cursors), under a name
/// that leaves KDE's own package room.
pub const PACKAGED_CURSOR_THEME: &str = "NIWOE_Breeze";

/// The cursor used when the chosen theme is not installed.
pub const FALLBACK_CURSOR_THEME: &str = "Adwaita";

#[derive(Debug, Clone)]
pub struct CursorConfig {
    pub theme: String,
    pub size: u32,
}

impl Default for CursorConfig {
    fn default() -> Self {
        Self {
            theme: DEFAULT_CURSOR_THEME.to_string(),
            size: 24,
        }
    }
}

#[derive(Debug, Clone)]
pub struct WallpaperConfig {
    pub path: String,
    pub mode: WallpaperMode,
}

impl Default for WallpaperConfig {
    fn default() -> Self {
        Self {
            path: String::new(),
            mode: WallpaperMode::Fill,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PinnedAppConfig {
    pub label: String,
    pub program: String,
    /// What follows the program, as for one from Flathub.
    pub args: Vec<String>,
    pub icon: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct PanelConfig {
    /// `None` until the user pins or unpins something: NIWOE's own.
    pub pinned: Option<Vec<PinnedAppConfig>>,
}

/// A wallpaper entry returned by scan_wallpaper_dirs.
/// Multiple resolution variants of the same pack are collapsed into one entry.
#[derive(Debug, Clone)]
pub struct WallpaperEntry {
    pub display_name: String,
    /// Largest landscape resolution of a verified pack, or the individual image.
    pub apply_path: String,
    /// The same image as apply_path, keeping thumbnail and selected image aligned.
    pub thumbnail_path: String,
}

#[derive(Default)]
pub struct NiwoeConfig {
    pub general: GeneralConfig,
    pub cursor: Option<CursorConfig>,
    pub wallpaper: Option<WallpaperConfig>,
    pub outputs: Vec<OutputEntry>,
    pub panel: PanelConfig,
    pub input: InputConfig,
    /// Named workspaces, in order (empty: niri's own dynamic ones only).
    pub workspaces: Vec<WorkspaceConfig>,
    /// To be pinned once: the programs of the taskbar up to 0.27.
    pub bound_programs: Option<BoundPrograms>,
}

impl NiwoeConfig {
    pub fn load() -> Self {
        let config_path = config_directory().join("config.toml");
        Self::load_or_default_from_path(&config_path)
    }

    pub fn reload(&mut self) -> Result<(), String> {
        let config_path = config_directory().join("config.toml");
        self.reload_from_path(&config_path)
    }

    pub fn reload_from_path(&mut self, path: &Path) -> Result<(), String> {
        if !path.exists() {
            info!("config file not found; using defaults ({:?})", path);
            *self = Self::default();
            return Ok(());
        }

        *self = Self::load_from(path)?;
        info!("Reloaded config from {:?}", path);
        Ok(())
    }

    pub(crate) fn load_from(path: &Path) -> Result<Self, String> {
        let raw = fs::read_to_string(path).map_err(|e| e.to_string())?;
        Self::parse(&raw)
    }

    pub(crate) fn parse(raw: &str) -> Result<Self, String> {
        let toml: NiwoeToml =
            toml::from_str(raw).map_err(|e| format!("TOML parse error: {}", e))?;
        let (workspaces, bound_programs) = toml.workspaces.read();

        Ok(Self {
            general: GeneralConfig {
                theme: toml.general.theme,
                // 0 is "off"; see set_idle_timeout_in_toml.
                idle_timeout_secs: toml.general.idle_timeout_secs.filter(|&secs| secs > 0),
                lock_on_idle: toml.general.lock_on_idle,
                suspend_after_secs: toml.general.suspend_after_secs.filter(|&secs| secs > 0),
                wallpaper_on_login: toml.general.wallpaper_on_login,
                clipboard_history: toml.general.clipboard_history,
                language: toml.general.language.filter(|l| !l.trim().is_empty()),
                access: Access {
                    high_contrast: toml.general.high_contrast,
                    text_percent: Access::known_text_size(toml.general.text_size),
                },
                layout: DesktopLayout::from_key(&toml.general.layout),
                side_by_side: toml.general.side_by_side,
                displays: DisplayUse::from_key(&toml.general.displays),
                clock: ClockStyle {
                    twelve_hours: toml.general.twelve_hours,
                    panel_date: PanelDate::from_key(&toml.general.panel_date),
                },
                weather: Weather {
                    on: toml.general.weather,
                    place: WeatherPlace::new(
                        &toml.general.weather_place,
                        toml.general.weather_north,
                        toml.general.weather_east,
                    ),
                },
            },
            cursor: toml.cursor.map(|cursor| CursorConfig {
                theme: cursor.theme,
                size: cursor.size,
            }),
            wallpaper: toml.wallpaper.map(|wallpaper| WallpaperConfig {
                path: wallpaper.path,
                mode: wallpaper.mode,
            }),
            input: toml.input,
            workspaces,
            bound_programs,
            outputs: toml
                .outputs
                .into_iter()
                .map(|(name, raw)| raw.into_entry(name))
                .collect::<Result<Vec<_>, String>>()?,
            panel: PanelConfig {
                pinned: toml.panel.pinned.map(|apps| {
                    apps.into_iter()
                        .map(|app| PinnedAppConfig {
                            label: app.label,
                            program: app.program,
                            args: app.args,
                            icon: app.icon,
                        })
                        .collect()
                }),
            },
        })
    }

    pub fn wallpaper_override(&self) -> Option<Wallpaper> {
        let wallpaper = self.wallpaper.as_ref()?;
        Some(Wallpaper {
            path: wallpaper.path.clone(),
            mode: wallpaper.mode,
        })
    }

    fn load_or_default_from_path(path: &Path) -> Self {
        if !path.exists() {
            info!("config file not found; using defaults ({:?})", path);
            return Self::default();
        }

        match Self::load_from(path) {
            Ok(config) => {
                info!("Loaded config from {:?}", path);
                config
            }
            Err(err) => {
                warn!(
                    "Failed to load config from {:?}: {} — using defaults",
                    path, err
                );
                Self::default()
            }
        }
    }
}

/// `$XDG_CONFIG_HOME/niwoe` (default `~/.config/niwoe`) holds `config.toml`.
/// Exposed so
/// other crates (e.g. the settings portal watcher) can reason about the
/// config file without re-deriving the path convention.
pub fn config_directory() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/root".to_string());
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| PathBuf::from(&home).join(".config"));
    static MIGRATED: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    MIGRATED.get_or_init(|| {
        if let Err(error) = crate::migration::migrate_legacy_at(&base) {
            warn!(%error, "Legacy configuration migration failed; originals retained");
        }
        if let Err(error) = crate::migration::migrate_legacy_themes_at(&data_home()) {
            warn!(%error, "Legacy user theme migration failed; originals retained");
        }
    });
    base.join("niwoe")
}

fn data_home() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/root".to_string());
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| PathBuf::from(home).join(".local/share"))
}

/// What NIWOE's programs keep for the user (`~/.local/share/niwoe`).
pub fn data_directory() -> PathBuf {
    data_home().join("niwoe")
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct PinnedAppToml {
    label: String,
    program: String,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default)]
    icon: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct PanelToml {
    pinned: Option<Vec<PinnedAppToml>>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
struct NiwoeToml {
    general: GeneralToml,
    cursor: Option<CursorToml>,
    wallpaper: Option<WallpaperToml>,
    outputs: BTreeMap<String, OutputToml>,
    panel: PanelToml,
    input: InputConfig,
    workspaces: WorkspacesToml,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
struct GeneralToml {
    theme: String,
    // No `serde(default)` of its own: a missing key must mean the five
    // minutes below, not "never lock".
    idle_timeout_secs: Option<u64>,
    lock_on_idle: bool,
    suspend_after_secs: Option<u64>,
    wallpaper_on_login: bool,
    clipboard_history: bool,
    language: Option<String>,
    high_contrast: bool,
    text_size: u32,
    layout: String,
    side_by_side: bool,
    displays: String,
    twelve_hours: bool,
    panel_date: String,
    weather: bool,
    weather_place: String,
    weather_north: i32,
    weather_east: i32,
}

impl Default for GeneralToml {
    fn default() -> Self {
        Self {
            theme: "dark".to_string(),
            idle_timeout_secs: Some(300),
            lock_on_idle: true,
            suspend_after_secs: None,
            wallpaper_on_login: false,
            clipboard_history: true,
            language: None,
            high_contrast: false,
            text_size: Access::default().text_percent,
            layout: DesktopLayout::default().key().to_string(),
            side_by_side: false,
            displays: DisplayUse::default().key().to_string(),
            twelve_hours: false,
            panel_date: PanelDate::default().key().to_string(),
            weather: false,
            weather_place: String::new(),
            weather_north: 0,
            weather_east: 0,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
struct CursorToml {
    theme: String,
    size: u32,
}

impl Default for CursorToml {
    fn default() -> Self {
        Self {
            theme: DEFAULT_CURSOR_THEME.to_string(),
            size: 24,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
struct WallpaperToml {
    path: String,
    mode: WallpaperMode,
}

impl Default for WallpaperToml {
    fn default() -> Self {
        Self {
            path: String::new(),
            mode: WallpaperMode::Fill,
        }
    }
}

// Keep the large config parser/save tests near the parser fixtures they cover;
// moving them below the save/wallpaper helpers would be a noisy-only diff.
#[cfg_attr(test, allow(clippy::items_after_test_module))]
#[cfg(test)]
#[path = "config_tests.rs"]
mod tests;

include!("config/mutation.rs");
include!("config/output_toml.rs");
include!("config/wallpapers.rs");
include!("config/write.rs");
include!("config/input.rs");
include!("config/workspaces.rs");
#[path = "config/wallpaper_catalog.rs"]
mod wallpaper_catalog;
