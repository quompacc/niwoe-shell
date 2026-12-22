//! The keyboard order of the Hub at rest. Every section's links follow
//! its content, in reading order: the program tiles, the store's card
//! below them, "Alle Programme ›", the window rows, "Alle anzeigen ›" (only
//! while windows are left over), the settings row, "Tastenkürzel ›" and
//! "Alle Einstellungen ›".
use super::{LINKS, SETTINGS_CHIPS};
use crate::hub_state::Target;
use crate::wayland::WindowInfo;
use niwoe_tokens::Hub;

const H: Hub = Hub::DEFAULT;

/// Where each item at rest sits in the keyboard order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RestOrder {
    /// Program tiles shown; they come first, as a grid.
    pub tiles: usize,
    /// Window rows shown.
    pub rows: usize,
    /// More windows are open than rows fit: "Alle anzeigen ›" is shown.
    pub more_windows: bool,
}

impl RestOrder {
    pub(crate) fn new(pinned: usize, windows: usize) -> Self {
        let rows = windows.min(H.window_rows as usize);
        Self {
            tiles: pinned.min(H.tiles()),
            rows,
            more_windows: windows > rows,
        }
    }

    /// The store's card, right after the tiles it sits below.
    pub(crate) fn store(self) -> usize {
        self.tiles
    }

    /// "Alle Programme ›", the programs section's link after its content.
    pub(crate) fn all_apps(self) -> usize {
        self.store() + 1
    }

    pub(crate) fn row(self, i: usize) -> usize {
        self.all_apps() + 1 + i
    }

    /// "Alle anzeigen ›", after the window rows, when it is shown.
    pub(crate) fn all_windows(self) -> Option<usize> {
        self.more_windows.then_some(self.row(self.rows))
    }

    pub(crate) fn chip(self, i: usize) -> usize {
        self.row(self.rows) + usize::from(self.more_windows) + i
    }

    /// The links beside the settings heading, after the settings row.
    pub(crate) fn link(self, i: usize) -> usize {
        self.chip(SETTINGS_CHIPS.len()) + i
    }

    /// Every stop at rest.
    pub(crate) fn len(self) -> usize {
        self.link(LINKS.len())
    }

    /// What stop `index` opens; window rows by `windows`.
    pub(crate) fn target(self, index: usize, windows: &[WindowInfo]) -> Option<Target> {
        if index < self.tiles {
            return Some(Target::Pinned(index));
        }
        if index == self.store() {
            return Some(Target::Store(crate::store::Section::Discover));
        }
        if index == self.all_apps() {
            return Some(Target::AllApps);
        }
        if index < self.row(self.rows) {
            return windows
                .get(index - self.row(0))
                .map(|w| Target::Window(w.id.clone()));
        }
        if Some(index) == self.all_windows() {
            return Some(Target::AllWindows);
        }
        if index < self.link(0) {
            return Some(Target::Settings(SETTINGS_CHIPS[index - self.chip(0)]));
        }
        LINKS.get(index - self.link(0)).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_follow_their_section_in_reading_order() {
        let windows: Vec<WindowInfo> = (0..5)
            .map(|i| WindowInfo {
                id: format!("w{i}"),
                workspace: 1,
                output: None,
                workspace_name: None,
                title: String::new(),
                app_id: None,
                minimized: false,
            })
            .collect();
        let order = RestOrder::new(8, windows.len());
        assert_eq!(order.tiles, H.tiles());
        let targets: Vec<_> = (0..order.len())
            .map(|i| order.target(i, &windows))
            .collect();
        assert_eq!(targets[3], Some(Target::Pinned(3)));
        assert_eq!(
            targets[4],
            Some(Target::Store(crate::store::Section::Discover))
        );
        assert_eq!(targets[5], Some(Target::AllApps));
        assert_eq!(targets[6], Some(Target::Window("w0".into())));
        assert_eq!(targets[8], Some(Target::Window("w2".into())));
        assert_eq!(targets[9], Some(Target::AllWindows));
        assert_eq!(targets[10], Some(Target::Settings(SETTINGS_CHIPS[0])));
        assert_eq!(targets[order.link(0)], Some(LINKS[0].clone()));
        assert_eq!(targets.last().cloned().flatten(), Some(LINKS[1].clone()));
        assert!(targets.iter().all(Option::is_some), "a stop opens nothing");
        assert_eq!(order.target(order.len(), &windows), None);

        // Without windows left over, "Alle anzeigen ›" is no stop.
        let few = RestOrder::new(0, 3);
        assert_eq!(few.all_windows(), None);
        assert_eq!(
            few.target(0, &windows),
            Some(Target::Store(crate::store::Section::Discover))
        );
        assert_eq!(few.target(1, &windows), Some(Target::AllApps));
        assert_eq!(few.chip(0), 5);
        assert!((0..few.len()).all(|i| few.target(i, &windows) != Some(Target::AllWindows)));
    }
}
