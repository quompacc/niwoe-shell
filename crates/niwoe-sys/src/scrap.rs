//! For tests: a file or folder that is gone when they are done with it,
//! also when they fail.

use std::ops::Deref;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct Scrap(PathBuf);

impl Scrap {
    /// A path in the folder for temporary files. Nothing is there yet.
    pub fn new(name: &str) -> Scrap {
        let path = std::env::temp_dir().join(format!("niwoe-{}-{name}", std::process::id()));
        let scrap = Scrap(path);
        scrap.clear();
        scrap
    }

    fn clear(&self) {
        // The one that is there decides; the other call does nothing.
        let _ = std::fs::remove_file(&self.0);
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Deref for Scrap {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<Path> for Scrap {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scrap {
    fn drop(&mut self) {
        self.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_stays() {
        let (file, dir) = (Scrap::new("scrap-datei"), Scrap::new("scrap-ordner"));
        std::fs::write(&file, "a").unwrap();
        std::fs::create_dir_all(dir.join("b/c")).unwrap();
        let paths = [file.to_owned(), dir.to_owned()];
        drop((file, dir));
        assert!(paths.iter().all(|p| !p.exists()));
    }
}
