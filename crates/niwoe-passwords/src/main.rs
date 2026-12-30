//! niwoe-passwords – NIWOE's password manager: `niwoe-passwords [database]`.
//! Reads KeePass databases; one process, as the user, without any
//! privilege. Docs: `docs/passwoerter.md`.

mod settings;
mod tree;
mod ui;

use std::path::{Path, PathBuf};

fn main() {
    niwoe_client::choose::if_asked();
    if let Err(e) = niwoe_sys::limits::keep_to_itself() {
        eprintln!("niwoe-passwords: memory is not protected: {e}");
        std::process::exit(1);
    }
    // Nothing of a database is ever logged.
    niwoe_client::start::log("passwords.log");
    niwoe_sys::panic_log::install_silent("niwoe-passwords", "passwords-panic.log");
    let here = std::env::current_dir().unwrap_or_else(|_| "/".into());
    let mut args = std::env::args_os().skip(1).peekable();
    args.next_if(|a| a == "--");
    let given = args.next().filter(|a| !a.is_empty());
    if let Err(e) = ui::run(given.map(|a| start(&a, &here))) {
        tracing::error!("{e}");
        eprintln!("niwoe-passwords: {e}");
        std::process::exit(1);
    }
}

/// The file of an argument: a path or a `file://` address.
fn start(given: &std::ffi::OsStr, here: &Path) -> PathBuf {
    let address = given.to_str().and_then(niwoe_mime::uri::to_path);
    address.unwrap_or_else(|| here.join(given))
}
