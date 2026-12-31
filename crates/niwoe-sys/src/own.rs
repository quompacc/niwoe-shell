//! The program that is running, to start it once more.

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

/// Where this program lies. After an update the kernel calls the file it was
/// started from "… (deleted)"; the new one lies where that was. `name` is
/// looked for in `PATH` when nothing else is known.
pub fn program(name: &str) -> PathBuf {
    let path = std::env::current_exe().ok();
    path.and_then(|p| there(&p)).unwrap_or_else(|| name.into())
}

fn there(path: &Path) -> Option<PathBuf> {
    if path.exists() {
        return Some(path.to_owned());
    }
    let before = path.as_os_str().as_bytes().strip_suffix(b" (deleted)")?;
    let path = PathBuf::from(OsStr::from_bytes(before));
    path.exists().then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn after_an_update_the_new_program_is_started() {
        let dir = crate::scrap::Scrap::new("own");
        std::fs::create_dir_all(&dir).unwrap();
        let (file, old) = (
            dir.join("niwoe-preview"),
            dir.join("niwoe-preview (deleted)"),
        );
        assert_eq!(there(&old), None);
        std::fs::write(&file, "").unwrap();
        assert_eq!(there(&file).as_deref(), Some(&*file));
        assert_eq!(there(&old).as_deref(), Some(&*file));
    }
}
