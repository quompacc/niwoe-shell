//! How the files are shown (`~/.config/niwoe/files.toml`): one choice for
//! every folder, as the menu shows it.

use std::path::PathBuf;

use niwoe_folder::browser::Sort;
use niwoe_sys::atomic_file::{write_atomic, MODE_PRIVATE};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Order {
    Name,
    Changed,
    Size,
}

impl Order {
    pub fn sort(self) -> Sort {
        match self {
            Order::Name => Sort::Name,
            Order::Changed => Sort::Modified,
            Order::Size => Sort::Size,
        }
    }

    pub fn of(sort: Sort) -> Order {
        match sort {
            Sort::Name => Order::Name,
            Sort::Modified => Order::Changed,
            Sort::Size => Order::Size,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Rows instead of tiles.
    pub list: bool,
    /// 0 small, 1 medium, 2 large tiles.
    pub tiles: usize,
    pub order: Order,
    pub descending: bool,
    pub hidden: bool,
    /// The small preview beside the files. Until 0.24.0 this was `details`
    /// and off.
    #[serde(rename = "preview")]
    pub details: bool,
    pub one_click: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            list: false,
            tiles: 1,
            order: Order::Name,
            descending: false,
            hidden: false,
            details: true,
            one_click: false,
        }
    }
}

fn file() -> PathBuf {
    niwoe_config::config_directory().join("files.toml")
}

impl Settings {
    pub fn load() -> Settings {
        Settings::read(&std::fs::read_to_string(file()).unwrap_or_default())
    }

    fn read(text: &str) -> Settings {
        let mut s: Settings = toml::from_str(text).unwrap_or_else(|e| {
            tracing::warn!("files.toml: {e}");
            Settings::default()
        });
        s.tiles = s.tiles.min(2);
        s
    }

    #[cfg_attr(test, allow(dead_code))]
    pub fn save(&self) {
        let Ok(text) = toml::to_string(self) else {
            return;
        };
        if let Err(e) = write_atomic(&file(), text.as_bytes(), MODE_PRIVATE) {
            tracing::warn!("files.toml: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_come_back_as_written_and_odd_files_do_no_harm() {
        let s = Settings {
            list: true,
            order: Order::Changed,
            descending: true,
            ..Settings::default()
        };
        assert_eq!(Settings::read(&toml::to_string(&s).unwrap()), s);
        // The old switch is no choice against the new preview.
        assert!(Settings::read("details = false").details);
        assert!(!Settings::read("preview = false").details);
        assert_eq!(Settings::read("tiles = 9").tiles, 2);
        assert_eq!(Settings::read("list = ["), Settings::default());
    }
}
