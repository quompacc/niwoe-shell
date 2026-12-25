//! Which previews a dialog wants (they are held in `files::held`): for the
//! focused file, the tiles in view and the large view.

use std::sync::Arc;

use niwoe_tokens::FileDialog;

use super::dialog::Dialog;
pub use crate::files::held::{key, Previews, Want};
use crate::files::Entry;

const D: FileDialog = FileDialog::DEFAULT;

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
