//! The previews a window holds: by file (path, time and size hashed into
//! a key) and box size. Missing ones are asked of the preview thread when
//! the window is about to draw (`wanted`), for the focused file, the
//! tiles in view and the large view; drawing only looks them up. A
//! limited number is kept, the longest unused go first.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use niwoe_tokens::FileDialog;

use super::preview::Preview;
use super::Entry;

const D: FileDialog = FileDialog::DEFAULT;
/// Most memory for the pictures of one window. On a 4K screen a large view
/// takes up to 30 MB, so the number alone is no limit.
const MAX_BYTES: usize = 192 << 20;

fn bytes(preview: Option<&Preview>) -> usize {
    match preview {
        Some(Preview::Image { image, .. }) => image.data().len(),
        _ => 0,
    }
}

/// The key of `e` in the open folder `dir`.
pub fn key(dir: &Path, e: &Entry) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    e.from.as_deref().unwrap_or(dir).hash(&mut h);
    e.name.hash(&mut h);
    e.mtime.hash(&mut h);
    e.size.hash(&mut h);
    h.finish()
}

/// What a window asks of the preview thread.
pub struct Want {
    pub key: u64,
    pub path: PathBuf,
    pub mime: Arc<str>,
    pub mtime: i64,
    pub size: u64,
    pub px: u32,
}

#[derive(Default)]
pub struct Previews {
    /// `None`: asked, not there yet.
    held: HashMap<(u64, u32), (Option<Preview>, u64)>,
    tick: u64,
    /// The listing the open questions belong to.
    generation: u64,
    /// How many are in sight at most; at least as many are kept.
    pub in_sight: usize,
}

impl Previews {
    fn most(&self) -> usize {
        D.preview_keep.max(2 * self.in_sight)
    }

    /// The preview thread drops the questions of an old listing without an
    /// answer; they are asked again.
    pub fn listing(&mut self, generation: u64) {
        if self.generation != generation {
            self.generation = generation;
            self.held.retain(|_, (preview, _)| preview.is_some());
        }
    }

    /// The preview of `key` at `px` if it arrived.
    pub fn get(&self, key: u64, px: u32) -> Option<&Preview> {
        self.held.get(&(key, px))?.0.as_ref()
    }

    /// The image of `key` at `px`, if it has one.
    pub fn image(&self, key: u64, px: u32) -> Option<&Arc<tiny_skia::Pixmap>> {
        match self.get(key, px)? {
            Preview::Image { image, .. } => Some(image),
            _ => None,
        }
    }

    /// Note that `key` at `px` is in use; true when it must be asked for.
    pub fn want(&mut self, key: u64, px: u32) -> bool {
        self.tick += 1;
        let tick = self.tick;
        match self.held.get_mut(&(key, px)) {
            Some(slot) => {
                slot.1 = tick;
                false
            }
            None => {
                self.held.insert((key, px), (None, tick));
                true
            }
        }
    }

    pub fn arrived(&mut self, key: u64, px: u32, preview: Preview) {
        self.tick += 1;
        let tick = self.tick;
        self.held.insert((key, px), (Some(preview), tick));
        let sum: usize = self.held.values().map(|(p, _)| bytes(p.as_ref())).sum();
        if self.held.len() > self.most() || sum > MAX_BYTES {
            self.shrink();
        }
    }

    /// Forget the longest unused previews down to three quarters of both
    /// limits; the newest always stays.
    fn shrink(&mut self) {
        let mut sizes: Vec<(u64, usize)> = self
            .held
            .values()
            .map(|(p, t)| (*t, bytes(p.as_ref())))
            .collect();
        sizes.sort_unstable_by(|a, b| b.cmp(a));
        let mut cut = u64::MAX;
        let mut sum = 0;
        for (i, (tick, size)) in sizes.into_iter().enumerate() {
            sum += size;
            if i > 0 && (i >= self.most() * 3 / 4 || sum > MAX_BYTES * 3 / 4) {
                break;
            }
            cut = tick;
        }
        self.held.retain(|_, (_, t)| *t >= cut);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_pictures_are_limited_by_their_size() {
        let mut p = Previews::default();
        for key in 0..40 {
            p.arrived(
                key,
                2000,
                Preview::Image {
                    image: Arc::new(tiny_skia::Pixmap::new(2000, 2000).unwrap()),
                    width: 1,
                    height: 1,
                },
            );
        }
        let sum: usize = p.held.values().map(|(p, _)| bytes(p.as_ref())).sum();
        assert!(sum <= MAX_BYTES, "{sum}");
        assert!(p.get(39, 2000).is_some() && p.get(38, 2000).is_some());
        assert!(p.get(0, 2000).is_none());
    }

    #[test]
    fn a_new_listing_asks_again_for_what_never_came() {
        let mut p = Previews::default();
        p.listing(1);
        assert!(p.want(7, 100));
        assert!(!p.want(7, 100));
        p.arrived(8, 100, Preview::None);
        p.listing(2);
        assert!(p.want(7, 100));
        assert!(!p.want(8, 100));
    }
}
