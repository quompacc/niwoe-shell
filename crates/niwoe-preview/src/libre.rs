//! LibreOffice, for changing what is only looked at here.

use std::path::Path;
use std::process::Command;

use niwoe_mime::{DesktopIndex, XdgDirs};

/// Its programs as Arch's package and Flathub name them: for texts, for
/// tables, and the one for all.
const TEXTS: [&str; 2] = ["libreoffice-writer", "org.libreoffice.LibreOffice.writer"];
const TABLES: [&str; 2] = ["libreoffice-calc", "org.libreoffice.LibreOffice.calc"];
const ALL: [&str; 2] = ["libreoffice-startcenter", "org.libreoffice.LibreOffice"];

fn index() -> DesktopIndex {
    DesktopIndex::load(&XdgDirs::from_env().with_desktop("niwoe"))
}

fn known<'a>(ids: impl IntoIterator<Item = &'a str>, index: &DesktopIndex) -> Option<String> {
    let mut ids = ids.into_iter().map(|id| format!("{id}.desktop"));
    ids.find(|id| index.get(id).is_some())
}

pub fn is_there() -> bool {
    known([TEXTS, TABLES, ALL].concat(), &index()).is_some()
}

/// The command that opens `path` with it; `None` when it is not installed.
pub fn command(path: &Path) -> Option<Command> {
    let index = index();
    let own = if crate::office::is_table(path) {
        TABLES
    } else {
        TEXTS
    };
    let id = known([own, ALL].concat(), &index)?;
    let paths = [path.to_owned()];
    niwoe_folder::launch::commands(&index, &id, &paths)?
        .into_iter()
        .next()
}

/// Its page in the store, where it can be installed.
pub fn store() {
    let package = "libreoffice-fresh".to_owned();
    if let Err(e) = niwoe_ctl::send(&niwoe_ctl::Command::StoreProgram(package)) {
        tracing::warn!("store: {e}");
    }
}
