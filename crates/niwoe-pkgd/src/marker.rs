//! The restart marker `/run/niwoe/restart-required` that the shell reads
//! (`restart_required.rs`): one short line with the reason. `/run` is a
//! tmpfs, so the restart removes it.

use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::Path;

pub const DIR: &str = "/run/niwoe";
pub const FILE: &str = "restart-required";

/// Writes the marker in `dir` (created 0755 when missing). The directory
/// must be root's and not writable by others, so nobody can swap the file
/// for a link; the file is replaced atomically.
pub fn write(dir: &Path, reason: &str) -> std::io::Result<()> {
    match std::fs::symlink_metadata(dir) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            std::fs::DirBuilder::new().mode(0o755).create(dir)?;
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755))?;
        }
        Err(e) => return Err(e),
        Ok(_) => {}
    }
    let meta = std::fs::symlink_metadata(dir)?;
    // SAFETY: geteuid has no preconditions.
    let me = unsafe { libc::geteuid() };
    if !meta.is_dir() || meta.uid() != me || meta.mode() & 0o022 != 0 {
        return Err(std::io::Error::other(format!(
            "{} ist kein eigenes, geschütztes Verzeichnis",
            dir.display()
        )));
    }
    let tmp = dir.join(format!(".{FILE}.tmp"));
    let _ = std::fs::remove_file(&tmp);
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o644)
        .custom_flags(libc::O_NOFOLLOW)
        .open(&tmp)?;
    let line: String = reason
        .chars()
        .filter(|c| !c.is_control())
        .take(120)
        .collect();
    file.write_all(line.as_bytes())?;
    file.write_all(b"\n")?;
    file.sync_all()?;
    std::fs::rename(&tmp, dir.join(FILE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_one_clean_line_and_replaces_it() {
        let root = std::env::temp_dir().join(format!("niwoe-marker-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let dir = root.join("niwoe");
        write(&dir, "Neuer Kernel\ninstalliert").unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join(FILE)).unwrap(),
            "Neuer Kernelinstalliert\n"
        );
        write(&dir, "Systembibliotheken aktualisiert").unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join(FILE)).unwrap(),
            "Systembibliotheken aktualisiert\n"
        );
        assert_eq!(std::fs::metadata(&dir).unwrap().mode() & 0o777, 0o755);
        // A link in place of the directory is refused.
        let link = root.join("link");
        std::os::unix::fs::symlink(&dir, &link).unwrap();
        assert!(write(&link, "x").is_err());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
