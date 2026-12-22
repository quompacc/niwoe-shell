//! The file type icons the dialogs have (from the icon theme, Papirus in
//! NIWOE), by type and size. Missing ones are asked of the worker once;
//! until they arrive a symbol stands in. Kept while the portal runs.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use tiny_skia::Pixmap;

use crate::files::worker::{Job, Worker};

#[derive(Default)]
pub struct Icons {
    theme: Arc<str>,
    found: HashMap<u32, HashMap<Arc<str>, Option<Arc<Pixmap>>>>,
    asked: HashSet<(Arc<str>, u32)>,
}

impl Icons {
    /// A new icon theme (the mode changed): forget what was loaded.
    pub fn set_theme(&mut self, theme: &str) {
        if *self.theme != *theme {
            self.theme = Arc::from(theme);
            self.found.clear();
            self.asked.clear();
        }
    }

    pub fn theme(&self) -> Arc<str> {
        Arc::clone(&self.theme)
    }

    /// The icon for logical `size` at the current scale.
    pub fn get(&self, mime: &str, size: u32) -> Option<&Arc<Pixmap>> {
        self.found
            .get(&niwoe_ui::scale::len(size))?
            .get(mime)?
            .as_ref()
    }

    /// Ask the worker for the icons of `mimes` at `size` physical pixels not
    /// yet known.
    pub fn want<'a>(
        &mut self,
        worker: &Worker,
        mimes: impl Iterator<Item = &'a Arc<str>>,
        size: u32,
    ) {
        for mime in mimes {
            let known = self
                .found
                .get(&size)
                .is_some_and(|m| m.contains_key(&**mime));
            if known || !self.asked.insert((Arc::clone(mime), size)) {
                continue;
            }
            worker.send(Job::Icon {
                theme: Arc::clone(&self.theme),
                mime: Arc::clone(mime),
                size,
            });
        }
    }

    /// An icon arrived (`None`: the theme has none for the type).
    pub fn arrived(&mut self, mime: Arc<str>, size: u32, image: Option<Arc<Pixmap>>) {
        self.asked.remove(&(Arc::clone(&mime), size));
        self.found.entry(size).or_default().insert(mime, image);
    }
}
