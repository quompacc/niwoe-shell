//! "The screen was locked just now", from the lock screen to programs that
//! then lock as well: a file in a folder of the user's runtime directory,
//! written anew each time. Nothing is asked and nothing waits, and the lock
//! screen needs no D-Bus. Follow the folder with [`crate::inotify`].

use std::io;
use std::path::{Path, PathBuf};

/// The folder to follow, made if need be. Nothing else is written there.
pub fn folder() -> io::Result<PathBuf> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
    let runtime = runtime.filter(|p| p.is_absolute());
    let runtime = runtime.ok_or_else(|| io::Error::other("XDG_RUNTIME_DIR is not set"))?;
    folder_in(&runtime)
}

fn folder_in(runtime: &Path) -> io::Result<PathBuf> {
    let folder = runtime.join("niwoe/screen-lock");
    std::fs::create_dir_all(&folder)?;
    Ok(folder)
}

/// The screen is locked now.
pub fn tell() -> io::Result<()> {
    tell_in(&folder()?)
}

fn tell_in(folder: &Path) -> io::Result<()> {
    std::fs::write(folder.join("locked"), "")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inotify::{each, Change, Followed};
    use std::os::fd::AsFd;

    #[test]
    fn every_lock_is_heard_also_the_second_one() {
        let base = crate::scrap::Scrap::new("screen-lock");
        let folder = folder_in(&base.join("run")).unwrap();
        let mut followed = Followed::new(None).unwrap();
        let fd = followed.events().unwrap();
        assert!(followed.follow(&folder));
        for _ in 0..2 {
            tell_in(&folder).unwrap();
            let mut heard = 0;
            // Told when nobody has the file open any more: a program another
            // test starts at this moment holds it until its exec.
            let since = std::time::Instant::now();
            while heard == 0 {
                assert!(since.elapsed().as_secs() < 10, "the lock was heard");
                each(fd.as_fd(), |e| {
                    heard += usize::from(followed.change(e) == Some(Change::Folder));
                });
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
    }
}
