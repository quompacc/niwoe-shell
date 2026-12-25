//! The worker's part of "Öffnen mit": what the dialog offers, with the
//! programs' icons; "Immer verwenden" into the user's mimeapps.list; the
//! way to the store in the shell.

use std::sync::Arc;

use niwoe_mime::{Associations, DesktopIndex};

use super::super::choices::{self, Choices};
use super::State;

impl State {
    /// The choices for `mime` with icons of `size` from `theme`.
    pub(super) fn choices(
        &mut self,
        mime: &str,
        sent: &[String],
        theme: &Arc<str>,
        size: u32,
    ) -> Choices {
        self.db();
        let apps = DesktopIndex::load(self.dirs());
        let assoc = Associations::load(self.dirs());
        let Some(db) = self.db.as_ref() else {
            return Choices::default();
        };
        let mut found = choices::build(mime, sent, db, &apps, &assoc);
        if size == 0 {
            return found;
        }
        // The store's offers with the catalogue's own icons, as the store
        // shows them.
        let icons = niwoe_catalog::extra::dir().join("icons");
        for offer in &mut found.store {
            offer.icon = ["svg", "png"].iter().find_map(|ext| {
                let path = icons.join(format!("{}.{ext}", offer.package));
                niwoe_icons::decode_file(&path, size)
                    .and_then(|image| niwoe_icons::icon_image_to_pixmap(&image))
                    .map(Arc::new)
            });
        }
        let lists = [&mut found.recommended, &mut found.others, &mut found.rest];
        for list in lists {
            for p in list.iter_mut() {
                let names = std::mem::take(&mut p.icon_names);
                p.icon = self.named_icon(theme, &names, size);
                p.icon_names = names;
            }
        }
        found
    }

    /// "Immer für … verwenden": `id` becomes the default for `mime` only
    /// (decision of the user), written atomically by niwoe-mime.
    pub(super) fn always(&mut self, mime: &str, id: &str) {
        let user = self.dirs().user_mimeapps();
        let desktop = format!("{id}.desktop");
        match niwoe_mime::set_default(&user, &[mime], &desktop) {
            Ok(()) => tracing::info!(mime, id, "default set"),
            Err(e) => tracing::warn!("default not set: {e}"),
        }
    }
}

/// Ask the shell to open its store (no shell: nothing happens).
pub(super) fn to_store(command: &niwoe_ctl::Command) {
    if let Err(e) = niwoe_ctl::send(command) {
        tracing::info!("store not opened: {e}");
    }
}
