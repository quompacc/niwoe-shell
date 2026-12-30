//! niwoe-passwords – NIWOE's password manager: `niwoe-passwords [database]`.
//! Reads KeePass databases; one process, as the user, without any
//! privilege. Docs: `docs/passwoerter.md`.

mod choose;
mod settings;
mod tree;
mod ui;

use std::path::{Path, PathBuf};

fn main() {
    choose::if_asked();
    keep_to_itself();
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

/// Passwords are in this program's memory: no core dump may write them to
/// the disk, and no other program of the user may read them through ptrace
/// or /proc (as the lock and the login do).
fn keep_to_itself() {
    let none = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: plain syscalls on this process with valid arguments.
    let kept = unsafe {
        libc::prctl(libc::PR_SET_DUMPABLE, 0, 0, 0, 0) == 0
            && libc::setrlimit(libc::RLIMIT_CORE, &none) == 0
    };
    if !kept {
        let e = std::io::Error::last_os_error();
        eprintln!("niwoe-passwords: memory is not protected: {e}");
        std::process::exit(1);
    }
}
