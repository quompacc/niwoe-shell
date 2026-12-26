//! The buttons of the page "Datensicherung": their ids and what they do.

use super::{folder::Purpose, update, view, worker, Follow, Note, Settings, Step};
use niwoe_backup::Every;
use std::path::Path;

/// Rows with a button of their own: drives, folders, backups.
pub(crate) const MAX_PLACES: usize = 12;
pub(crate) const MAX_FOLDERS: usize = 30;
pub(crate) const MAX_SNAPSHOTS: usize = 80;
/// Backups in one place.
pub(crate) const MAX_FOUND: usize = 20;
const MAX_KEY: usize = 256;

pub(crate) const DAYS: [(&str, u32); 4] = [
    ("backup-days-3", 3),
    ("backup-days-7", 7),
    ("backup-days-14", 14),
    ("backup-days-30", 30),
];
pub(crate) const WEEKS: [(&str, u32); 4] = [
    ("backup-weeks-0", 0),
    ("backup-weeks-4", 4),
    ("backup-weeks-8", 8),
    ("backup-weeks-12", 12),
];
pub(crate) const MONTHS: [(&str, u32); 4] = [
    ("backup-months-0", 0),
    ("backup-months-6", 6),
    ("backup-months-12", 12),
    ("backup-months-24", 24),
];
pub(crate) const EVERY: [(&str, Every); 4] = [
    ("backup-every-hour", Every::Hour),
    ("backup-every-day", Every::Day),
    ("backup-every-week", Every::Week),
    ("backup-every-never", Every::Never),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    SetUp,
    UseExisting,
    /// Back to the start of the page.
    Home,
    Place(usize),
    /// Go on with a backup that is in the place.
    Take(usize),
    /// Make one there.
    New,
    /// Look for drives again.
    Search,
    Network,
    OtherFolder,
    CopyKey,
    PrintKey,
    ShowKey,
    HideKey,
    Start,
    Paste,
    Unlock,
    Now,
    Stop,
    Every(Every),
    Days(u32),
    Weeks(u32),
    Months(u32),
    On(bool),
    Folders,
    AddFolder,
    DropFolder(usize),
    Restore,
    Browse(usize),
    All(usize),
    StopBrowsing,
    OpenRestored,
}

const PLAIN: [(&str, Action); 26] = [
    ("backup-set-up", Action::SetUp),
    ("backup-existing", Action::UseExisting),
    ("backup-home", Action::Home),
    ("backup-new", Action::New),
    ("backup-search", Action::Search),
    ("backup-network", Action::Network),
    ("backup-other", Action::OtherFolder),
    ("backup-key-copy", Action::CopyKey),
    ("backup-key-print", Action::PrintKey),
    ("backup-key-show", Action::ShowKey),
    ("backup-key-hide", Action::HideKey),
    ("backup-start", Action::Start),
    ("backup-paste", Action::Paste),
    ("backup-unlock", Action::Unlock),
    ("backup-now", Action::Now),
    ("backup-stop", Action::Stop),
    ("backup-on", Action::On(true)),
    ("backup-off", Action::On(false)),
    ("backup-folders", Action::Folders),
    ("backup-folder-add", Action::AddFolder),
    ("backup-restore", Action::Restore),
    ("backup-browse-end", Action::StopBrowsing),
    ("backup-restored-open", Action::OpenRestored),
    ("backup-every-hour", Action::Every(Every::Hour)),
    ("backup-every-day", Action::Every(Every::Day)),
    ("backup-every-week", Action::Every(Every::Week)),
];

impl Action {
    pub(crate) fn parse(id: &str) -> Option<Self> {
        let rest = id.strip_prefix("backup-")?;
        if let Some((_, action)) = PLAIN.iter().find(|(name, _)| *name == id) {
            return Some(*action);
        }
        if id == "backup-every-never" {
            return Some(Self::Every(Every::Never));
        }
        let (kind, number) = rest.rsplit_once('-')?;
        let number: usize = number.parse().ok()?;
        match kind {
            "place" => Some(Self::Place(number)),
            "take" => Some(Self::Take(number)),
            "folder-drop" => Some(Self::DropFolder(number)),
            "browse" => Some(Self::Browse(number)),
            "all" => Some(Self::All(number)),
            "days" => Some(Self::Days(number as u32)),
            "weeks" => Some(Self::Weeks(number as u32)),
            "months" => Some(Self::Months(number as u32)),
            _ => None,
        }
    }

    pub(crate) fn run(self) -> Follow {
        let v = view();
        // A hint about the last click goes with the next one.
        update(|v| v.note = None);
        match self {
            Self::SetUp => to_places(false),
            Self::UseExisting => to_places(true),
            Self::Home => update(|v| v.step = Step::Home),
            Self::Place(index) => {
                let place = v.places.as_ref().and_then(|list| list.get(index));
                if let (Some(place), Step::Places { existing }) = (place, &v.step) {
                    worker::choose(place.clone(), *existing);
                }
            }
            Self::Take(index) => {
                if let Step::Which { found, .. } = &v.step {
                    if let Some(found) = found.get(index) {
                        worker::take(found.path.clone());
                    }
                }
            }
            Self::New => {
                if let Step::Which { new: Some(new), .. } = v.step {
                    worker::make(new);
                }
            }
            Self::Search => {
                update(|v| v.places = None);
                worker::list_places();
            }
            Self::Network => return Follow::Network,
            Self::OtherFolder => {
                if let Step::Places { existing } = v.step {
                    return Follow::Pick(Purpose::Place { existing });
                }
            }
            Self::CopyKey | Self::PrintKey => {
                let key = match &v.step {
                    Step::Key { key, .. } => Some(key.clone()),
                    _ => v.key.clone(),
                };
                if let Some(key) = key {
                    worker::hand_out(key, self == Self::PrintKey);
                }
            }
            Self::ShowKey => {
                let key = niwoe_backup::key::read(&super::key_file()).ok();
                update(|v| v.key = key);
            }
            Self::HideKey => update(|v| v.key = None),
            Self::Start => {
                if let Step::Key { target, key } = v.step {
                    worker::set_up(target, key);
                }
            }
            Self::Paste => worker::paste_key(),
            Self::Unlock => unlock(),
            Self::Now => worker::back_up(),
            Self::Stop => worker::stop(),
            Self::Every(every) => change(|s| s.every = every),
            Self::Days(n) if DAYS.iter().any(|(_, d)| *d == n) => change(|s| s.keep.days = n),
            Self::Weeks(n) if WEEKS.iter().any(|(_, w)| *w == n) => change(|s| s.keep.weeks = n),
            Self::Months(n) if MONTHS.iter().any(|(_, m)| *m == n) => {
                change(|s| s.keep.months = n);
            }
            Self::Days(_) | Self::Weeks(_) | Self::Months(_) => {}
            Self::On(on) => change(|s| s.on = on),
            Self::Folders => update(|v| v.step = Step::Folders),
            Self::AddFolder => return Follow::Pick(Purpose::LeaveOut),
            Self::DropFolder(index) => change(|s| {
                if index < s.exclude.len() {
                    s.exclude.remove(index);
                }
            }),
            Self::Restore => {
                update(|v| v.step = Step::Restore);
                worker::list_snapshots();
            }
            Self::Browse(index) => {
                if let Some(snapshot) = snapshot(&v, index) {
                    worker::browse(snapshot);
                }
            }
            Self::All(index) => {
                if let Some(snapshot) = snapshot(&v, index) {
                    worker::restore(snapshot);
                }
            }
            Self::StopBrowsing => worker::stop_browsing(),
            Self::OpenRestored => {
                if let Some(Note::Restored(path)) = v.note {
                    return Follow::Open(path);
                }
            }
        }
        Follow::Nothing
    }
}

fn snapshot(v: &super::View, index: usize) -> Option<niwoe_backup::Snapshot> {
    v.snapshots.as_ref()?.as_ref().ok()?.get(index).cloned()
}

fn to_places(existing: bool) {
    update(|v| {
        v.step = Step::Places { existing };
        v.places = None;
    });
    worker::list_places();
}

/// A folder was picked in the dialog.
pub(super) fn chosen(folder: &Path, existing: bool) {
    use niwoe_backup::places::{Kind, Place};
    let place = Place {
        kind: Kind::Folder,
        path: folder.to_path_buf(),
        name: String::new(),
        free: None,
        closed: false,
        detail: String::new(),
    };
    worker::choose(place, existing);
}

/// A folder to leave out was picked; only one inside the home folder makes
/// sense, and not the home folder itself.
pub(super) fn leave_out(folder: &Path) {
    let inside = super::home().is_some_and(|home| folder.starts_with(&home) && folder != home);
    if inside {
        change(|s| {
            if s.exclude.len() < MAX_FOLDERS && !s.exclude.iter().any(|f| f == folder) {
                s.exclude.push(folder.to_path_buf());
                s.exclude.sort();
            }
        });
    }
}

/// Changes the settings and keeps them; what could not be kept is undone.
fn change(f: impl FnOnce(&mut Settings)) {
    let Some(mut settings) = view().settings else {
        return;
    };
    f(&mut settings);
    match niwoe_backup::settings::save(&super::settings_file(), &settings) {
        Ok(()) => update(|v| v.settings = Some(settings)),
        Err(error) => {
            tracing::warn!("backup settings: {error}");
            update(|v| v.note = Some(Note::NotSaved));
        }
    }
}

fn unlock() {
    if let Step::Unlock { target, typed, .. } = view().step {
        let key = typed.trim().to_string();
        if !key.is_empty() {
            worker::take_over(target, key);
        }
    }
}

/// Whether the page takes the keys: a key is being typed.
pub(crate) fn typing() -> bool {
    let v = view();
    v.work.is_none() && matches!(v.step, Step::Unlock { .. })
}

/// Adds to the typed key, at most what a key can be long.
pub(super) fn type_text(text: &str) {
    update(|v| {
        if let Step::Unlock { typed, failed, .. } = &mut v.step {
            *failed = None;
            let room = MAX_KEY.saturating_sub(typed.chars().count());
            typed.extend(text.chars().filter(|c| !c.is_control()).take(room));
        }
    });
}

/// A key of the keyboard while [`typing`].
pub(crate) fn press(keysym: smithay_client_toolkit::seat::keyboard::Keysym) {
    use smithay_client_toolkit::seat::keyboard::Keysym;
    match keysym {
        Keysym::Return | Keysym::KP_Enter => unlock(),
        Keysym::Escape => update(|v| v.step = Step::Home),
        Keysym::BackSpace => update(|v| {
            if let Step::Unlock { typed, .. } = &mut v.step {
                typed.pop();
            }
        }),
        _ => {
            if let Some(ch) = keysym.key_char() {
                type_text(ch.encode_utf8(&mut [0; 4]));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_choice_has_its_action() {
        for (id, action) in PLAIN {
            assert_eq!(Action::parse(id), Some(action));
        }
        for (id, every) in EVERY {
            assert_eq!(Action::parse(id), Some(Action::Every(every)));
        }
        for (id, n) in DAYS {
            assert_eq!(Action::parse(id), Some(Action::Days(n)));
        }
        for (id, n) in WEEKS {
            assert_eq!(Action::parse(id), Some(Action::Weeks(n)));
        }
        for (id, n) in MONTHS {
            assert_eq!(Action::parse(id), Some(Action::Months(n)));
        }
        assert_eq!(Action::parse("backup-browse-3"), Some(Action::Browse(3)));
        assert_eq!(Action::parse("backup-take-2"), Some(Action::Take(2)));
        assert_eq!(Action::parse("backup-all-0"), Some(Action::All(0)));
        for id in ["backup-", "backup-x-1", "backup-all-x", "restore-go"] {
            assert_eq!(Action::parse(id), None, "{id}");
        }
    }

    #[test]
    fn the_standard_retention_is_one_of_the_choices() {
        let keep = niwoe_backup::Keep::default();
        assert!(DAYS.iter().any(|(_, n)| *n == keep.days));
        assert!(WEEKS.iter().any(|(_, n)| *n == keep.weeks));
        assert!(MONTHS.iter().any(|(_, n)| *n == keep.months));
    }
}
