//! The look the user chose: mode, text size, font and icons.

use std::os::fd::AsFd;

use niwoe_scene::Style;
use niwoe_sys::inotify::{self, Change, Followed};
use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::{Interest, LoopHandle, Mode, PostAction};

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

/// Call `restyle` whenever NIWOE's settings change, for a program that
/// follows nothing else. Without a watch the look stays as it is.
pub fn follow<U: 'static>(handle: &LoopHandle<'static, U>, restyle: impl Fn(&mut U) + 'static) {
    let follow = || -> Result<(), String> {
        let followed = Followed::new(Some(&niwoe_config::config_directory()));
        let mut followed = followed.map_err(|e| e.to_string())?;
        let fd = followed.events().map_err(|e| e.to_string())?;
        let source = Generic::new(fd, Interest::READ, Mode::Level);
        let inserted = handle.insert_source(source, move |_, fd, ui| {
            let mut changed = false;
            inotify::each(fd.as_fd(), |event| {
                changed |= followed.change(event) == Some(Change::Settings);
            });
            if changed {
                restyle(ui);
            }
            Ok(PostAction::Continue)
        });
        inserted.map(drop).map_err(|e| e.to_string())
    };
    if let Err(e) = follow() {
        tracing::warn!("inotify: {e}");
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    fn sources(dir: &Path, all: &mut String) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                sources(&path, all);
            } else if path.extension().is_some_and(|e| e == "rs") {
                all.push_str(&std::fs::read_to_string(&path).unwrap());
            }
        }
    }

    /// The mail once stayed dark while everything around it turned light.
    #[test]
    fn every_program_with_a_window_follows_the_look() {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let mut programs = 0;
        for entry in std::fs::read_dir(crates).unwrap() {
            let dir = entry.unwrap().path();
            if dir.ends_with("niwoe-client") || !dir.join("src").is_dir() {
                continue;
            }
            let mut all = String::new();
            sources(&dir.join("src"), &mut all);
            if all.contains("Pane::open(") {
                programs += 1;
                assert!(all.contains(".set_look("), "{}", dir.display());
            }
            // Windows of their own making.
            let own = ["niwoe-player", "niwoe-preview"];
            if own.iter().any(|name| dir.ends_with(name)) {
                let follows = ["fn other_colors(", ".restyle("];
                assert!(follows.iter().any(|f| all.contains(f)), "{}", dir.display());
            }
        }
        assert!(programs >= 4, "only {programs} found");
    }
}
