//! The catalogue's program icons (`icons/<paket>.svg|png`, see
//! `niwoe_catalog::extra`), rastered when first shown and kept.
//!
//! The draw path only looks up: an icon not rastered yet is queued for a
//! worker and the letter shows until the worker wakes the shell. Key:
//! package and edge in pixels. Bound: [`MAX_ENTRIES`] pictures (about
//! 2 MB at the largest size); past it the cache starts over. Lifetime: the
//! shell's; a new read of the catalogue with other files clears it.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use tiny_skia::Pixmap;

/// Pictures kept at most, over all sizes.
const MAX_ENTRIES: usize = 384;

enum Slot {
    Queued,
    Done(Option<Arc<Pixmap>>),
}

#[derive(Default)]
struct Art {
    /// Package → its icon file, from the last read of the catalogue.
    files: Arc<HashMap<String, PathBuf>>,
    /// Edge → package → picture.
    slots: HashMap<u32, HashMap<Box<str>, Slot>>,
    count: usize,
    queue: Vec<(Box<str>, PathBuf, u32)>,
    working: bool,
}

fn art() -> &'static Mutex<Art> {
    static ART: OnceLock<Mutex<Art>> = OnceLock::new();
    ART.get_or_init(Default::default)
}

/// Takes the icon files of a new read; other files clear the pictures.
pub(crate) fn set_files(files: &Arc<HashMap<String, PathBuf>>) {
    let Ok(mut art) = art().lock() else {
        return;
    };
    if Arc::ptr_eq(&art.files, files) || *art.files == **files {
        return;
    }
    art.files = files.clone();
    art.slots.clear();
    art.count = 0;
}

/// The icon of `package` for a logical `size` at the scale of this draw, when rastered; else it is queued and
/// `None` until the worker is done.
pub(crate) fn get(package: &str, size: u32) -> Option<Arc<Pixmap>> {
    let size = niwoe_ui::scale::len(size);
    let mut art = art().lock().ok()?;
    if let Some(slot) = art.slots.get(&size).and_then(|m| m.get(package)) {
        return match slot {
            Slot::Done(picture) => picture.clone(),
            Slot::Queued => None,
        };
    }
    let path = art.files.get(package)?.clone();
    if art.count >= MAX_ENTRIES {
        art.slots.clear();
        art.count = 0;
    }
    art.count += 1;
    art.slots
        .entry(size)
        .or_default()
        .insert(package.into(), Slot::Queued);
    art.queue.push((package.into(), path, size));
    if !std::mem::replace(&mut art.working, true) {
        start_worker();
    }
    None
}

fn start_worker() {
    let spawned = std::thread::Builder::new()
        .name("niwoe-store-art".into())
        .spawn(|| loop {
            let next = art().lock().ok().and_then(|mut a| {
                let next = a.queue.pop();
                if next.is_none() {
                    a.working = false;
                }
                next
            });
            let Some((package, path, size)) = next else {
                super::scan::notify();
                return;
            };
            let picture = crate::icons::decode_file(&path, size)
                .as_ref()
                .and_then(crate::icons::icon_image_to_pixmap)
                .map(Arc::new);
            if let Ok(mut a) = art().lock() {
                // Still wanted (no new catalogue in between).
                if let Some(slot) = a.slots.get_mut(&size).and_then(|m| m.get_mut(&*package)) {
                    *slot = Slot::Done(picture);
                }
            }
        });
    if let Err(e) = spawned {
        tracing::warn!("store: icons: {e}");
        if let Ok(mut a) = art().lock() {
            a.working = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_icon_is_rastered_in_the_background_and_kept() {
        let dir = std::env::temp_dir().join(format!("niwoe-store-art-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let svg = dir.join("testpaket.svg");
        std::fs::write(
            &svg,
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10" fill="#3060c0"/></svg>"##,
        )
        .unwrap();
        let files = Arc::new(HashMap::from([("testpaket".to_string(), svg)]));
        set_files(&files);
        assert!(get("unbekannt", 24).is_none());
        let first = get("testpaket", 24);
        let mut picture = first;
        for _ in 0..200 {
            if picture.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
            picture = get("testpaket", 24);
        }
        let picture = picture.expect("rastered");
        assert_eq!((picture.width(), picture.height()), (24, 24));
        // Kept: the same picture again, no new raster.
        assert!(Arc::ptr_eq(&picture, &get("testpaket", 24).unwrap()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
