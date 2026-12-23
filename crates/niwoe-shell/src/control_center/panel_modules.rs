//! What the panel shows besides Hub, windows and clock, and in what order.
//! A change applies and is saved at once (`panel.toml`).
use niwoe_config::panel_preferences::{PanelModule, PanelPreferences};
use niwoe_i18n::t;
use std::path::Path;

pub(crate) const MODULES: [PanelModule; 4] = [
    PanelModule::Tray,
    PanelModule::Screenshot,
    PanelModule::Search,
    PanelModule::Status,
];

/// The switch and the grip of each module on the page "Desktop".
pub(crate) const SWITCH_IDS: [&str; 4] = ["bar-part-0", "bar-part-1", "bar-part-2", "bar-part-3"];
pub(crate) const GRIP_IDS: [&str; 4] = ["bar-grip-0", "bar-grip-1", "bar-grip-2", "bar-grip-3"];

fn module_of(ids: &[&str; 4], id: &str) -> Option<PanelModule> {
    let index = ids.iter().position(|other| *other == id)?;
    Some(MODULES[index])
}

pub(crate) fn switched_by(id: &str) -> Option<PanelModule> {
    module_of(&SWITCH_IDS, id)
}

pub(crate) fn gripped_by(id: &str) -> Option<PanelModule> {
    module_of(&GRIP_IDS, id)
}

/// Its name and what it is for.
pub(crate) fn texts(module: PanelModule) -> (&'static str, &'static str) {
    match module {
        PanelModule::Tray => (t!("Status icons"), t!("Icons and menus of open apps")),
        PanelModule::Screenshot => (t!("Screenshot"), t!("Take a screenshot")),
        PanelModule::Search => (t!("Search"), t!("Open Hub and search")),
        PanelModule::Status => (
            t!("System status"),
            t!("Network, volume and battery if present"),
        ),
    }
}

/// Show or hide `module`; a new one comes last.
pub(crate) fn toggled(modules: &[PanelModule], module: PanelModule) -> Vec<PanelModule> {
    let mut next = modules.to_vec();
    match next.iter().position(|other| *other == module) {
        Some(at) => {
            next.remove(at);
        }
        None => next.push(module),
    }
    next
}

/// `module` at place `to`; the others close up.
pub(crate) fn moved(modules: &[PanelModule], module: PanelModule, to: usize) -> Vec<PanelModule> {
    let mut next = modules.to_vec();
    if let Some(at) = next.iter().position(|other| *other == module) {
        next.remove(at);
        next.insert(to.min(next.len()), module);
    }
    next
}

/// A module being dragged on the page "Desktop": which one, and where the
/// first row of the list is.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PanelDrag {
    pub(crate) module: PanelModule,
    pub(crate) top: i32,
}

pub(crate) struct PanelUi {
    pub modules: Vec<PanelModule>,
    /// Why the last change was not saved, or the file not read.
    pub error: String,
}

impl Default for PanelUi {
    fn default() -> Self {
        Self {
            modules: PanelPreferences::default().modules,
            error: String::new(),
        }
    }
}

impl PanelUi {
    /// Read the saved document. An unreadable one keeps the last known
    /// modules and says so.
    pub fn load_from(&mut self, path: &Path) {
        match PanelPreferences::load(path) {
            Ok(saved) => {
                self.modules = saved.modules;
                self.error.clear();
            }
            Err(error) => self.error = error,
        }
    }

    /// Save what is shown now. When that fails, what is saved comes back.
    pub fn save_to(&mut self, path: &Path) {
        let result = PanelPreferences::load(path).and_then(|saved| {
            let next = PanelPreferences {
                schema_version: 1,
                revision: saved.revision.saturating_add(1),
                modules: self.modules.clone(),
            };
            next.save(path, saved.revision)
        });
        match result {
            Ok(()) => self.error.clear(),
            Err(error) => {
                self.load_from(path);
                self.error = error;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("niwoe-panel-ui-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn a_change_is_saved_and_read_again() {
        let dir = temp_dir("save");
        let path = dir.join("panel.toml");
        let mut ui = PanelUi::default();
        for expected in 1..3 {
            ui.modules = toggled(&ui.modules, PanelModule::Search);
            ui.save_to(&path);
            assert_eq!(ui.error, "");
            let saved = PanelPreferences::load(&path).unwrap();
            assert_eq!((saved.revision, &saved.modules), (expected, &ui.modules));
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_unreadable_document_is_not_overwritten() {
        let dir = temp_dir("bad");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("panel.toml");
        std::fs::write(&path, "schema_version = 9").unwrap();
        let mut ui = PanelUi::default();
        ui.save_to(&path);
        assert!(!ui.error.is_empty());
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "schema_version = 9"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn modules_move_to_every_place_and_past_the_end_to_the_last() {
        use PanelModule::{Search, Status, Tray};
        let modules = [Tray, Search, Status];
        assert_eq!(moved(&modules, Tray, 1), [Search, Tray, Status]);
        assert_eq!(moved(&modules, Status, 0), [Status, Tray, Search]);
        assert_eq!(moved(&modules, Tray, 9), [Search, Status, Tray]);
        // One that is hidden has no place.
        assert_eq!(moved(&modules, PanelModule::Screenshot, 0), modules);
    }
}
