//! One shell per Wayland session.
//!
//! A second `niwoe-shell` in the same session would map a second panel,
//! start autostart programs again and fight the first one for its D-Bus
//! names. So the first process takes `$XDG_RUNTIME_DIR/niwoe/
//! shell-<WAYLAND_DISPLAY>.lock` before anything else and keeps it for its
//! life; the guard holds it across restarts of its own shell, and the
//! kernel releases it when the guard dies. A nested session has another
//! `WAYLAND_DISPLAY` and so its own lock.

use std::fs::File;
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;

/// Exit code of a shell that found another shell in its session.
pub(crate) const ALREADY_RUNNING: u8 = 4;

/// What the session lock said.
pub(crate) enum Instance {
    /// This is the session's shell; the lock (if one could be taken) lasts
    /// as long as the file is open.
    First(Option<File>),
    /// Another shell holds the lock.
    Second,
}

/// Take the session's shell lock. Without a usable runtime directory the
/// shell runs unguarded by it (logged), as before.
pub(crate) fn take() -> Instance {
    let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join("niwoe"))
    else {
        tracing::warn!("XDG_RUNTIME_DIR unset; not checking for another shell");
        return Instance::First(None);
    };
    if let Err(error) = std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)
    {
        tracing::warn!("shell lock directory {}: {error}", dir.display());
        return Instance::First(None);
    }
    let name = niwoe_sys::single_instance::session_lock_name(
        "shell",
        std::env::var("WAYLAND_DISPLAY").ok().as_deref(),
    );
    let path = dir.join(name);
    match niwoe_sys::single_instance::try_lock(&path) {
        Ok(Some(file)) => Instance::First(Some(file)),
        Ok(None) => {
            tracing::error!(
                "another niwoe-shell already runs in this session ({} is held); exiting",
                path.display()
            );
            Instance::Second
        }
        Err(error) => {
            tracing::warn!("shell lock {}: {error}", path.display());
            Instance::First(None)
        }
    }
}
