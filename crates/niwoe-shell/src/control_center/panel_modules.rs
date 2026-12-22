//! Leiste modules: which status modules the panel shows and in what order.
use niwoe_config::panel_preferences::{PanelModule, PanelPreferences};
use niwoe_i18n::t;
use std::path::Path;

pub(crate) const MODULES: [PanelModule; 4] = [
    PanelModule::Tray,
    PanelModule::Screenshot,
    PanelModule::Search,
    PanelModule::Status,
];
pub(crate) fn label(module: PanelModule) -> &'static str {
    match module {
        PanelModule::Tray => t!("Status icons"),
        PanelModule::Screenshot => t!("Screenshot"),
        PanelModule::Search => t!("Search"),
        PanelModule::Status => t!("System status"),
    }
}

pub(crate) fn change_module(modules: &mut Vec<PanelModule>, index: usize) {
    let Some(module) = MODULES.get(index / 3) else {
        return;
    };
    let position = modules.iter().position(|m| m == module);
    match (index % 3, position) {
        (0, Some(p)) => {
            modules.remove(p);
        }
        (0, None) => modules.push(*module),
        (1, Some(p)) if p > 0 => modules.swap(p, p - 1),
        (2, Some(p)) if p + 1 < modules.len() => modules.swap(p, p + 1),
        _ => {}
    }
}

pub(crate) struct PanelUi {
    pub open: bool,
    pub ready: bool,
    pub revision: u64,
    pub draft_revision: u64,
    pub saved: Vec<PanelModule>,
    pub draft: Vec<PanelModule>,
    pub focus: usize,
    pub message: String,
    /// `message` reports an error.
    pub failed: bool,
}
impl Default for PanelUi {
    fn default() -> Self {
        Self {
            open: false,
            ready: false,
            revision: 0,
            draft_revision: 0,
            saved: PanelPreferences::default().modules,
            draft: PanelPreferences::default().modules,
            focus: 0,
            message: String::new(),
            failed: false,
        }
    }
}
impl PanelUi {
    /// Read the saved document. An unreadable one keeps the last known
    /// modules, reports the error and disables saving.
    pub fn load_from(&mut self, path: &Path) {
        match PanelPreferences::load(path) {
            Ok(saved) => {
                if self.open && saved.revision > self.draft_revision {
                    self.message = t!(
                        "The panel was changed elsewhere. Your draft is kept; Cancel reloads it."
                    )
                    .into();
                }
                self.revision = saved.revision;
                self.saved = saved.modules;
                self.ready = true;
                if !self.open {
                    self.draft = self.saved.clone();
                    self.draft_revision = self.revision;
                }
            }
            Err(error) => {
                self.message = error;
                self.failed = true;
                self.ready = false;
            }
        }
    }
    /// Write the draft. Success closes the form; a conflict keeps the draft
    /// and rebases it, so saving again is an explicit overwrite.
    pub fn save_to(&mut self, path: &Path) {
        let next = PanelPreferences {
            schema_version: 1,
            revision: self.draft_revision.saturating_add(1),
            modules: self.draft.clone(),
        };
        match next.save(path, self.draft_revision) {
            Ok(()) => {
                self.revision = next.revision;
                self.draft_revision = next.revision;
                self.saved = next.modules;
                self.message = t!("Panel saved").into();
                self.failed = false;
                self.open = false;
            }
            Err(error) => {
                if let Ok(current) = PanelPreferences::load(path) {
                    self.revision = current.revision;
                    self.draft_revision = current.revision;
                    self.saved = current.modules;
                }
                self.message = error;
                self.failed = true;
            }
        }
    }
    pub fn effective(&self) -> &[PanelModule] {
        if self.open {
            &self.draft
        } else {
            &self.saved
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
    fn saving_writes_the_draft_and_closes_the_form() {
        let dir = temp_dir("save");
        let path = dir.join("panel.toml");
        let mut ui = PanelUi::default();
        ui.load_from(&path);
        assert!(ui.ready);
        ui.open = true;
        ui.draft = vec![PanelModule::Search];
        ui.save_to(&path);
        assert!(!ui.open);
        assert_eq!(ui.saved, [PanelModule::Search]);
        assert_eq!(PanelPreferences::load(&path).unwrap().revision, 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_conflict_keeps_the_draft_and_allows_an_explicit_retry() {
        let dir = temp_dir("conflict");
        let path = dir.join("panel.toml");
        let mut ui = PanelUi::default();
        ui.load_from(&path);
        ui.open = true;
        ui.draft = vec![PanelModule::Tray];
        // Someone else saves first.
        PanelPreferences {
            schema_version: 1,
            revision: 1,
            modules: vec![PanelModule::Status],
        }
        .save(&path, 0)
        .unwrap();
        ui.save_to(&path);
        assert!(ui.open && ui.message.contains("Konflikt"));
        assert_eq!(ui.effective(), [PanelModule::Tray]);
        assert_eq!(ui.saved, [PanelModule::Status]);
        ui.save_to(&path);
        assert!(!ui.open);
        assert_eq!(
            PanelPreferences::load(&path).unwrap().modules,
            [PanelModule::Tray]
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_unreadable_document_keeps_the_known_modules_and_blocks_saving() {
        let dir = temp_dir("bad");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("panel.toml");
        std::fs::write(&path, "schema_version = 9").unwrap();
        let mut ui = PanelUi::default();
        ui.load_from(&path);
        assert!(!ui.ready && !ui.message.is_empty());
        assert_eq!(ui.saved, PanelPreferences::default().modules);
        let _ = std::fs::remove_dir_all(dir);
    }
}
