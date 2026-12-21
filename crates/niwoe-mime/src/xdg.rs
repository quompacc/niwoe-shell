//! The XDG base directories the readers search, in precedence order.

use std::path::PathBuf;

/// Where the XDG files live. Built from the environment
/// ([`XdgDirs::from_env`]) or by hand in tests.
#[derive(Debug, Clone, Default)]
pub struct XdgDirs {
    /// `$XDG_CONFIG_HOME` (`~/.config`): the user's `mimeapps.list`.
    pub config_home: PathBuf,
    /// `$XDG_CONFIG_DIRS` (`/etc/xdg`), most important first.
    pub config_dirs: Vec<PathBuf>,
    /// `$XDG_DATA_HOME` (`~/.local/share`).
    pub data_home: PathBuf,
    /// `$XDG_DATA_DIRS` (`/usr/local/share:/usr/share`), most important first.
    pub data_dirs: Vec<PathBuf>,
    /// `$XDG_CURRENT_DESKTOP`, lowercase, for `<desktop>-mimeapps.list`.
    pub desktops: Vec<String>,
    /// Locale keys for translated names, best first (`de_DE`, `de`).
    pub locales: Vec<String>,
}

impl XdgDirs {
    pub fn from_env() -> Self {
        let env = |key: &str| std::env::var_os(key).filter(|value| !value.is_empty());
        let home = env("HOME").map(PathBuf::from).unwrap_or_default();
        let split = |key: &str, fallback: &str| -> Vec<PathBuf> {
            std::env::split_paths(&env(key).unwrap_or_else(|| fallback.into()))
                .filter(|dir| dir.is_absolute())
                .collect()
        };
        let desktops = env("XDG_CURRENT_DESKTOP")
            .map(|value| {
                value
                    .to_string_lossy()
                    .split(':')
                    .filter(|name| !name.is_empty())
                    .map(str::to_lowercase)
                    .collect()
            })
            .unwrap_or_default();
        let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .find_map(|key| env(key))
            .map(|value| value.to_string_lossy().into_owned())
            .unwrap_or_default();
        Self {
            config_home: env("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".config")),
            config_dirs: split("XDG_CONFIG_DIRS", "/etc/xdg"),
            data_home: env("XDG_DATA_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".local/share")),
            data_dirs: split("XDG_DATA_DIRS", "/usr/local/share:/usr/share"),
            desktops,
            locales: niwoe_app_catalog::locale_keys(&locale),
        }
    }

    /// With `desktop` (lowercase) as the most important desktop, unless
    /// it is named already. The NIWOE shell runs under niri's
    /// `XDG_CURRENT_DESKTOP=niri` but starts programs with `NIWOE`; it
    /// reads `niwoe-mimeapps.list` like the programs it starts.
    pub fn with_desktop(mut self, desktop: &str) -> Self {
        let desktop = desktop.to_lowercase();
        if !self.desktops.contains(&desktop) {
            self.desktops.insert(0, desktop);
        }
        self
    }

    /// The data directories, the user's first.
    pub fn data(&self) -> impl Iterator<Item = &PathBuf> {
        std::iter::once(&self.data_home).chain(&self.data_dirs)
    }

    /// The `applications` folders, the user's first.
    pub fn application_dirs(&self) -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = Vec::new();
        for dir in self.data().map(|d| d.join("applications")) {
            if !dirs.contains(&dir) {
                dirs.push(dir);
            }
        }
        dirs
    }

    /// The `mime` folders of shared-mime-info, the user's first.
    pub fn mime_dirs(&self) -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = Vec::new();
        for dir in self.data().map(|d| d.join("mime")) {
            if !dirs.contains(&dir) {
                dirs.push(dir);
            }
        }
        dirs
    }

    /// The `mimeapps.list` files in lookup order (XDG MIME Applications
    /// spec): config before data, desktop-specific before plain.
    pub fn mimeapps_files(&self) -> Vec<PathBuf> {
        let config = std::iter::once(&self.config_home).chain(&self.config_dirs);
        let data = self.application_dirs();
        let mut files = Vec::new();
        for dir in config.cloned().chain(data) {
            for desktop in &self.desktops {
                let file = dir.join(format!("{desktop}-mimeapps.list"));
                if !files.contains(&file) {
                    files.push(file);
                }
            }
            let file = dir.join("mimeapps.list");
            if !files.contains(&file) {
                files.push(file);
            }
        }
        files
    }

    /// The only file NIWOE writes: `$XDG_CONFIG_HOME/mimeapps.list`.
    pub fn user_mimeapps(&self) -> PathBuf {
        self.config_home.join("mimeapps.list")
    }
}
