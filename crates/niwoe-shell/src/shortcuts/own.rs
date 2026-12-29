//! The keys of NIWOE's own compositor. They are fixed there; asked for when
//! the page or the Hub opens.

use niwoe_i18n::{mark, t};

use super::{key_labels, Group, Shortcut, ShortcutList};

/// Blocking: runs on a worker.
pub(super) fn load() -> ShortcutList {
    match niwoe_niri::socket_path().and_then(|path| niwoe_niri::keys(&path)) {
        Ok(keys) => ShortcutList::Ready(from_keys(&keys)),
        Err(error) => {
            tracing::warn!(%error, "shortcuts: the compositor did not tell them");
            ShortcutList::Failed(String::new())
        }
    }
}

/// The keys of NIWOE's own compositor.
pub(super) fn from_keys(keys: &[niwoe_niri::Key]) -> Vec<Shortcut> {
    let mut list: Vec<Shortcut> = keys
        .iter()
        .map(|key| {
            let (mods, trigger) = niwoe_niri::binds::key_identity(&key.key);
            Shortcut {
                title: title_of(&key.title),
                keys: key_labels(&key.key),
                group: match key.group.as_str() {
                    "hub" => Group::HubAndBar,
                    "windows" => Group::Windows,
                    "workspaces" => Group::Workspaces,
                    "programs" => Group::Programs,
                    _ => Group::System,
                },
                id: format!("{mods}+{trigger}"),
            }
        })
        .collect();
    list.sort_by_key(|shortcut| shortcut.group);
    list
}

/// An English title of the compositor in the current language.
fn title_of(title: &str) -> String {
    let number = title.rsplit_once(' ').map(|(_, last)| last);
    let number = number.filter(|last| last.bytes().all(|b| b.is_ascii_digit()));
    match number {
        Some(n) if title.starts_with("Go to") => t!("Go to workspace {number}", number = n),
        Some(n) => t!("Move window to workspace {number}", number = n),
        None => niwoe_i18n::from_english(title).unwrap_or(title).into(),
    }
}

/// Titles only NIWOE's own compositor has; `title_of` looks them up.
const _: [&str; 7] = [
    mark!("Minimize window"),
    mark!("Window to the left side"),
    mark!("Window to the right side"),
    mark!("Window up or maximized"),
    mark!("Window down or free again"),
    mark!("Windows side by side or free"),
    mark!("Magnifier"),
];
