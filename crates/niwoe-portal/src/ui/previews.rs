//! The previews a dialog holds: by file (path, time and size hashed into
//! a key) and box size. Missing ones are asked of the preview thread when
//! the window is about to draw (`wanted`), for the focused file, the
//! tiles in view and the large view; drawing only looks them up. A
//! limited number is kept, the longest unused go first.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use niwoe_tokens::FileDialog;

use super::dialog::Dialog;
use crate::files::preview::Preview;
use crate::files::Entry;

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
}

impl Previews {
    /// The preview thread drops the questions of an old listing without an
    /// answer; they are asked again.
    fn listing(&mut self, generation: u64) {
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
    fn want(&mut self, key: u64, px: u32) -> bool {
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
        if self.held.len() > D.preview_keep || sum > MAX_BYTES {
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
            if i > 0 && (i >= D.preview_keep * 3 / 4 || sum > MAX_BYTES * 3 / 4) {
                break;
            }
            cut = tick;
        }
        self.held.retain(|_, (_, t)| *t >= cut);
    }
}

impl Dialog {
    /// The box of the facts column's preview; like the other boxes in
    /// physical pixels.
    pub fn facts_px(&self) -> u32 {
        let w = self.layout.facts.w - 2.0 * D.grid_pad as f32;
        self.scale.len(w.max(0.0).round() as u32)
    }

    /// The box of a tile's preview: one size for every window width, so
    /// a resize keeps what is there (tiles fit it in with `contain`).
    pub fn tile_px(&self) -> u32 {
        self.scale.len(D.thumb_height as u32 * 3 / 2)
    }

    /// The box of the large view.
    pub fn quick_px(&self) -> u32 {
        let r = self.quick_rect();
        let side = r.w.max(r.h) - 2.0 * D.quick_pad as f32;
        self.scale.len(side.max(0.0).round() as u32)
    }

    /// The large view: over the files and the facts.
    pub fn quick_rect(&self) -> super::layout::Rect {
        let l = &self.layout;
        let right = if l.facts.w > 0.0 {
            l.facts.right()
        } else {
            l.card.right()
        };
        super::layout::Rect::new(l.card.x, l.card.y, right - l.card.x, l.card.h)
    }

    /// What is missing for the next frame.
    pub fn wanted(&mut self) -> Vec<Want> {
        self.previews.listing(self.browser.generation);
        let mut out = Vec::new();
        let dir = self.browser.dir.clone();
        let facts_px = if self.layout.facts.w > 0.0 && self.texts.target.is_none() {
            self.facts_px()
        } else {
            0
        };
        let quick_px = if self.quick { self.quick_px() } else { 0 };
        let tile_px = self.tile_px();
        let mut ask = |previews: &mut Previews, e: &Entry, px: u32| {
            if e.dir || px == 0 {
                return;
            }
            let key = key(&dir, e);
            if previews.want(key, px) {
                out.push(Want {
                    key,
                    path: e.path_in(&dir),
                    mime: Arc::clone(&e.mime),
                    mtime: e.mtime,
                    size: e.size,
                    px,
                });
            }
        };
        if let Some(e) = self.browser.focused() {
            ask(&mut self.previews, e, facts_px);
            ask(&mut self.previews, e, quick_px);
        }
        if self.content.grid && self.hold.is_none() {
            for vis in self.content.visible_range(self.scroll) {
                if let Some(e) = self.browser.entry(vis) {
                    ask(&mut self.previews, e, tile_px);
                }
            }
        }
        out
    }
}

#[cfg(test)]
#[path = "preview_tests.rs"]
mod tests;
