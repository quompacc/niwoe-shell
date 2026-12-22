//! Drawing previews (step 6): the box at the top of the facts column, the
//! pictures in the grid's tiles and the large view over the files (Space).
//! Only looks previews up; asking for them happens before the frame.

use niwoe_i18n::t;
use niwoe_scene::draw::{line_height, text, text_centered};
use niwoe_tokens::{FileDialog, Palette};
use tiny_skia::PixmapMut;

use super::dialog::Dialog;
use super::layout::Rect;
use super::paint::{self, round_fill, text_fit};
use super::previews::key;
use super::render::Frame;
use crate::files::preview::Preview;
use crate::files::Entry;

const D: FileDialog = FileDialog::DEFAULT;

/// The focused file's preview in the facts column, in `inner`; returns
/// the box it took, or `None` when there is nothing to show (the icon
/// box stays).
pub fn facts_box(out: &mut PixmapMut, dialog: &Dialog, p: Palette, inner: Rect) -> Option<Rect> {
    let e = dialog.browser.focused()?;
    let k = key(&dialog.browser.dir, e);
    let preview = dialog.previews.get(k, dialog.facts_px())?;
    let r = Rect::new(inner.x, inner.y, inner.w, D.preview_height as f32);
    draw(out, preview, p, r)?;
    Some(r)
}

/// `preview` in the box `r` (with its fill); `None` when it has nothing.
fn draw(out: &mut PixmapMut, preview: &Preview, p: Palette, r: Rect) -> Option<()> {
    match preview {
        Preview::Image { image, .. } => {
            round_fill(out, r, D.card_radius as f32 - 2.0, FileDialog::fill(p));
            let pad = D.row_gap as f32 * 2.0;
            let inside = Rect::new(r.x + pad, r.y + pad, r.w - 2.0 * pad, r.h - 2.0 * pad);
            paint::image(out, image, inside);
        }
        Preview::Text { head, .. } => {
            round_fill(out, r, D.card_radius as f32 - 2.0, FileDialog::fill(p));
            let pad = D.card_pad as f32 + D.row_gap as f32;
            let lh = line_height(D.caption_size);
            let mut y = r.y + pad;
            for line in head.iter() {
                if y + lh > r.bottom() - pad {
                    break;
                }
                text_fit(
                    out,
                    line,
                    D.caption_size,
                    r.x + pad,
                    y,
                    r.w - 2.0 * pad,
                    p.text,
                );
                y += lh;
            }
        }
        Preview::None => return None,
    }
    Some(())
}

/// A tile's picture in `thumb`, if one arrived; false leaves the icon.
pub fn tile(out: &mut PixmapMut, dialog: &Dialog, e: &Entry, thumb: Rect) -> bool {
    if e.dir {
        return false;
    }
    let k = key(&dialog.browser.dir, e);
    let Some(image) = dialog.previews.image(k, dialog.tile_px()) else {
        return false;
    };
    let pad = D.row_gap as f32;
    let inside = Rect::new(
        thumb.x + pad,
        thumb.y + pad,
        thumb.w - 2.0 * pad,
        thumb.h - 2.0 * pad,
    );
    paint::image(out, image, inside);
    true
}

/// The large view (Space): a veil over the dialog and the focused file
/// as large as the files and facts together.
pub fn quick(out: &mut PixmapMut, dialog: &Dialog, frame: &Frame<'_>) {
    if !dialog.quick {
        return;
    }
    let Some(e) = dialog.browser.focused() else {
        return;
    };
    let p = frame.style.palette;
    let l = &dialog.layout;
    let all = Rect::new(0.0, 0.0, l.width, l.height);
    round_fill(out, all, D.corner_radius as f32, FileDialog::veil(p));
    let r = dialog.quick_rect();
    round_fill(out, r, D.card_radius as f32, p.surface_alt);
    let pad = D.quick_pad as f32;
    let title_h = line_height(D.title_size);
    let top = r.y + pad;
    let hint = t!("Space or Esc closes");
    let hint_w = niwoe_ui::measure_text(hint, D.caption_size).0 as f32;
    let room = r.w - 2.0 * pad - hint_w - D.content_gap as f32;
    text_fit(out, &e.name, D.title_size, r.x + pad, top, room, p.text);
    text(
        out,
        hint,
        D.caption_size,
        r.right() - pad - hint_w,
        top + (title_h - line_height(D.caption_size)) / 2.0,
        p.text_dim,
    );
    let body = Rect::new(
        r.x + pad,
        top + title_h + D.content_gap as f32,
        r.w - 2.0 * pad,
        r.bottom() - pad - (top + title_h + D.content_gap as f32),
    );
    let k = key(&dialog.browser.dir, e);
    let shown = match dialog.previews.get(k, dialog.quick_px()) {
        Some(preview) => draw(out, preview, p, body).is_some(),
        None => {
            let mid = body.x + body.w / 2.0;
            let y = body.middle() - line_height(D.body_size) / 2.0;
            text_centered(
                out,
                t!("Loading …##preview"),
                D.body_size,
                mid,
                y,
                p.text_dim,
            );
            true
        }
    };
    if !shown {
        let icon = frame.icons.get(&e.mime, D.grid_icon);
        let sym = niwoe_ui::effect::Symbol::Document;
        paint::icon_or(out, icon, sym, p.text_dim, body, D.grid_icon);
        let y = body.middle() + D.grid_icon as f32;
        let mid = body.x + body.w / 2.0;
        text_centered(out, t!("No preview"), D.small_size, mid, y, p.text_dim);
    }
}
