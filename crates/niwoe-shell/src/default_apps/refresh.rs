//! Serialized refresh/write requests and verified outcomes for the Settings
//! worker. Writes go to the user's `mimeapps.list` through `niwoe-mime`
//! (atomic) and count only when a fresh read shows them.
use super::{DefaultAppCategory, Snapshot, Subject};
use niwoe_i18n::t;
use niwoe_mime::{Associations, DesktopIndex, MimeDb, Origin, XdgDirs};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ChangeRequest {
    /// Make `id` the program for `subject`.
    Pick { subject: Subject, id: String },
    /// "Auf Vorgaben zurücksetzen": drop the user's own defaults of every
    /// type the page knows.
    Reset,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ChangeOutcome {
    Saved,
    Reset,
    Failed,
}

#[derive(Default)]
pub(crate) struct UiState {
    pub busy: bool,
    /// Shown instead of the page's description; empty at rest.
    pub message: String,
}

impl UiState {
    pub(crate) fn start(&mut self, writing: bool) {
        self.busy = true;
        self.message = if writing {
            t!("Saving and checking the association …")
        } else {
            t!("Reading apps and associations …")
        }
        .into();
    }

    /// The worker ended without an answer.
    pub(crate) fn fail(&mut self) {
        self.busy = false;
        self.message = t!("The associations could not be read. Open the page again.").into();
    }

    pub(crate) fn finish(&mut self, outcome: Option<&ChangeOutcome>) {
        self.busy = false;
        self.message = match outcome {
            Some(ChangeOutcome::Reset) => {
                t!("Your own associations were removed. NIWOE's defaults apply.").into()
            }
            Some(ChangeOutcome::Failed) => {
                t!("The association was not fully applied. What was read is shown.").into()
            }
            Some(ChangeOutcome::Saved) | None => String::new(),
        };
    }
}

pub(crate) struct RefreshData {
    pub snapshot: Snapshot,
    pub outcome: Option<ChangeOutcome>,
}

impl RefreshData {
    pub(crate) fn load(icon_config: &(String, String), request: Option<ChangeRequest>) -> Self {
        let dirs = super::xdg_dirs();
        let db = MimeDb::load(&dirs);
        let apps = DesktopIndex::load(&dirs);
        let outcome = request.map(|request| apply(&dirs, &db, &apps, request));
        let mut snapshot = Snapshot::read(&db, &apps, &Associations::load(&dirs));
        snapshot.prepare_icons(icon_config);
        Self { snapshot, outcome }
    }
}

/// Every type of every category, the ones a reset clears.
fn all_mimes() -> Vec<&'static str> {
    DefaultAppCategory::ALL
        .iter()
        .flat_map(|c| c.all_mimes().iter().copied())
        .collect()
}

pub(crate) fn apply(
    dirs: &XdgDirs,
    db: &MimeDb,
    apps: &DesktopIndex,
    request: ChangeRequest,
) -> ChangeOutcome {
    let user_file = dirs.user_mimeapps();
    match request {
        ChangeRequest::Pick { subject, id } => {
            let mimes = subject.mimes();
            let Some(&first) = mimes.first() else {
                return ChangeOutcome::Failed;
            };
            // Resolve again after the click: the program may be gone.
            let offered = Associations::load(dirs).candidates(first, db, apps);
            let valid = apps.get(&id).is_some()
                && offered
                    .exact
                    .iter()
                    .chain(&offered.related)
                    .any(|c| *c == id);
            if !valid {
                return ChangeOutcome::Failed;
            }
            if let Err(error) = niwoe_mime::set_default(&user_file, mimes, &id) {
                tracing::warn!("default apps: writing {}: {error}", user_file.display());
                return ChangeOutcome::Failed;
            }
            let written = Associations::load(dirs);
            let all = mimes
                .iter()
                .all(|mime| written.default_for(mime, apps) == Some((id.clone(), Origin::User)));
            if all {
                ChangeOutcome::Saved
            } else {
                ChangeOutcome::Failed
            }
        }
        ChangeRequest::Reset => {
            let mimes = all_mimes();
            if let Err(error) = niwoe_mime::reset_defaults(&user_file, &mimes) {
                tracing::warn!("default apps: resetting {}: {error}", user_file.display());
                return ChangeOutcome::Failed;
            }
            let written = Associations::load(dirs);
            let mine = mimes.iter().any(|mime| {
                written
                    .listed_default(mime, |_| true)
                    .is_some_and(|(_, origin)| origin == Origin::User)
            });
            if mine {
                ChangeOutcome::Failed
            } else {
                ChangeOutcome::Reset
            }
        }
    }
}

#[cfg(test)]
mod tests;
