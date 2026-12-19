//! Keep exactly one agent alive across shell/watchdog restarts.
//! The kernel releases the advisory lock on crash; never unlink its inode.
use std::{fs::File, io, path::Path};

pub fn acquire() -> io::Result<Option<File>> {
    let directory = std::env::var_os("XDG_RUNTIME_DIR")
        .ok_or_else(|| io::Error::other("XDG_RUNTIME_DIR is required for the agent lock"))?;
    niwoe_sys::single_instance::try_lock(&Path::new(&directory).join("niwoe-polkit-agent.lock"))
}
