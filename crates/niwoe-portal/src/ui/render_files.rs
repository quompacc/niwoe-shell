//! Drawing the files: the column heads, the rows of the list or the pills
//! and tiles of the grid (on their own canvas, scrolled), the scroll bar,
//! the note under them and the facts of the focused item.

use niwoe_i18n::t;
use std::collections::HashMap;

use niwoe_scene::draw::{fill, line_height, rounded, symbol, text};
use niwoe_scene::Style;
use niwoe_tokens::{Color, FileDialog, Files};
use niwoe_ui::effect::Symbol;
use tiny_skia::PixmapMut;

use super::content::Columns;
use super::dialog::{Dialog, Purpose};
use super::layout::{Rect, Target};
use super::paint::{self, round_fill, state_fill, text_fit};
use super::render::Frame;
use super::render_preview;
use super::render_search;
use crate::files::browser::Sort;
use crate::files::picture::{self, folder};
use crate::files::Entry;

const D: FileDialog = FileDialog::DEFAULT;

/// Names cut to their room, kept between frames so a frame only cuts a
/// name once: by name, for the generation of the listing and the room.
#[derive(Default)]
pub struct Names {
    generation: u64,
    cut: HashMap<Box<str>, (i32, Box<str>)>,
}

impl Names {
    fn fit<'a>(&'a mut self, generation: u64, name: &'a str, room: f32, size: f32) -> &'a str {
        if self.generation != generation {
            self.generation = generation;
            self.cut.clear();
        }
        if niwoe_ui::measure_text(name, size).0 as f32 <= room {
            return name;
        }
        let room_px = room as i32;
        let stale = self.cut.get(name).is_none_or(|(r, _)| *r != room_px);
        if stale {
            let cut = niwoe_ui::truncate_to_fit(name, room_px, size).into_boxed_str();
            self.cut.insert(name.into(), (room_px, cut));
        }
        self.cut.get(name).map_or(name, |(_, cut)| cut)
    }
}

fn top_in(r: Rect, size: f32) -> f32 {
    r.y + (r.h - line_height(size)) / 2.0
}

fn fallback(e: &Entry) -> Symbol {
    if e.dir {
        Symbol::Folder
    } else {
        Symbol::Document
    }
}

/// The column heads of the list and the note under the files.
pub fn head_and_note(out: &mut PixmapMut, dialog: &Dialog, style: &Style) {
    let p = style.palette;
    let c = &dialog.content;
    let b = &dialog.browser;
    if c.head.h > 0.0 && dialog.hold.is_none() {
        let cols = &dialog.columns;
        let size = D.caption_size;
        let top = top_in(c.head, size);
        let date = if b.view == crate::files::browser::View::Recent {
            t!("Used")
        } else {
            t!("Changed")
        };
        for (label, x, sort, right) in [
            (t!("Name"), cols.name_x, Sort::Name, false),
            (date, cols.date_x, Sort::Modified, false),
            (t!("Size"), cols.size_right, Sort::Size, true),
        ] {
            let w = niwoe_ui::measure_text(label, size).0 as f32;
            let arrow = D.crumb_icon as f32;
            let active = b.sort == sort;
            let lx = if right {
                c.head.x + x - w - if active { arrow } else { 0.0 }
            } else {
                c.head.x + x
            };
            let ink = if dialog.hover == Target::Head(sort) {
                p.text
            } else {
                p.text_dim
            };
            text(out, label, size, lx, top, ink);
            if active {
                let icon = if b.descending {
                    Symbol::ChevronDown
                } else {
                    Symbol::ChevronUp
                };
                symbol(
                    out,
                    icon,
                    ink,
                    D.crumb_icon - 2,
                    lx + w + 2.0,
                    c.head.middle(),
                );
            }
        }
    }
    let note = &dialog.texts.note;
    if c.note.h > 0.0 && !note.is_empty() {
        let ink = if b.error.is_some() || dialog.trouble.is_some() {
            p.error
        } else {
            p.text_dim
        };
        let x = c.note.x + D.row_pad as f32;
        symbol(out, Symbol::Info, ink, D.crumb_icon, x, c.note.middle());
        let tx = x + D.crumb_icon as f32 + D.card_pad as f32;
        text_fit(
            out,
            note,
            D.caption_size,
            tx,
            top_in(c.note, D.caption_size),
            c.note.right() - tx - dialog.fix_rect.w,
            ink,
        );
    }
}

/// The shown items onto `out`, the viewport's own canvas.
pub fn items(out: &mut PixmapMut, dialog: &Dialog, frame: &Frame<'_>, names: &mut Names) {
    let c = &dialog.content;
    let scroll = dialog.scroll;
    let p = frame.style.palette;
    if c.grid {
        let files = dialog.texts.files_caps.as_str();
        for (label, y) in [(t!("FOLDERS"), c.folders_label), (files, c.files_label)] {
            if let Some(y) = y {
                text(
                    out,
                    label,
                    D.caps_size,
                    D.nav_gap as f32 * 2.0,
                    y - scroll,
                    p.text_dim,
                );
            }
        }
    }
    for vis in c.visible_range(scroll) {
        let Some(e) = dialog.browser.entry(vis) else {
            continue;
        };
        let r = c.items[vis];
        let r = Rect::new(r.x, r.y - scroll, r.w, r.h);
        let hover = dialog.hover == Target::Item(vis);
        let focused = dialog.browser.focus == Some(vis);
        if !c.grid {
            row(out, dialog, frame, names, e, r, hover, focused);
        } else if e.dir {
            pill(out, dialog, frame, names, e, r, hover, focused);
        } else {
            tile(out, dialog, frame, names, e, r, hover, focused);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn row(
    out: &mut PixmapMut,
    d: &Dialog,
    f: &Frame<'_>,
    names: &mut Names,
    e: &Entry,
    r: Rect,
    hover: bool,
    focused: bool,
) {
    let p = f.style.palette;
    let radius = D.row_radius as f32;
    if let Some(color) = state_fill(p, e.chosen, hover, false) {
        round_fill(out, r, radius, color);
    }
    if focused {
        paint::focus_ring(out, p, r, radius);
    }
    let cols: &Columns = &d.columns;
    if let Some(x) = cols.check_x {
        paint::check(out, p, r.x + x, r.middle(), e.chosen);
    }
    let slot = D.icon_slot as f32;
    let icon_r = Rect::new(r.x + cols.icon_x, r.middle() - slot / 2.0, slot, slot);
    if e.dir {
        let high = Files::DEFAULT.row_folder as f32;
        let x = icon_r.x + (slot - picture::width(high)) / 2.0;
        folder(out, p, e.theme, high, x, r.middle());
    } else {
        let icon = f.icons.get(&e.mime, D.list_icon);
        let ink = p.text_dim;
        paint::icon_or(out, icon, fallback(e), ink, icon_r, D.list_icon);
    }
    // Saving: files are there to lend a name, so they step back.
    let lend = e.hidden || (d.purpose == Purpose::Save && !e.dir);
    let ink = if lend { p.text_dim } else { p.text };
    let name = names.fit(d.browser.generation, &e.name, cols.name_w, D.body_size);
    let x = r.x + cols.name_x;
    render_search::name(out, p, e, name, x, r, cols.name_w, ink);
    let small = D.small_size;
    let top = top_in(r, small);
    text(out, &e.date, small, r.x + cols.date_x, top, p.text_dim);
    let w = niwoe_ui::measure_text(&e.amount, small).0 as f32;
    text(
        out,
        &e.amount,
        small,
        r.x + cols.size_right - w,
        top,
        p.text_dim,
    );
}

#[allow(clippy::too_many_arguments)]
fn pill(
    out: &mut PixmapMut,
    d: &Dialog,
    f: &Frame<'_>,
    names: &mut Names,
    e: &Entry,
    r: Rect,
    hover: bool,
    focused: bool,
) {
    let p = f.style.palette;
    let back = state_fill(p, e.chosen, hover, false).unwrap_or(FileDialog::fill(p));
    round_fill(out, r, r.h / 2.0, back);
    if focused {
        paint::focus_ring(out, p, r, r.h / 2.0);
    }
    let x = r.x + D.crumb_pad as f32 + D.row_gap as f32;
    let high = Files::DEFAULT.row_folder as f32;
    folder(out, p, e.theme, high, x, r.middle());
    let tx = x + picture::width(high) + D.card_pad as f32;
    let room = r.right() - tx - D.crumb_pad as f32;
    let name = names.fit(d.browser.generation, &e.name, room, D.small_size);
    text(out, name, D.small_size, tx, top_in(r, D.small_size), p.text);
}

#[allow(clippy::too_many_arguments)]
fn tile(
    out: &mut PixmapMut,
    d: &Dialog,
    f: &Frame<'_>,
    names: &mut Names,
    e: &Entry,
    r: Rect,
    hover: bool,
    focused: bool,
) {
    let p = f.style.palette;
    let radius = D.tile_radius as f32;
    if let Some(color) = state_fill(p, e.chosen, hover, false) {
        round_fill(out, r, radius, color);
    }
    if focused {
        paint::focus_ring(out, p, r, radius);
    }
    let pad = D.tile_pad as f32;
    let thumb = Rect::new(r.x + pad, r.y + pad, r.w - 2.0 * pad, D.thumb_height as f32);
    round_fill(out, thumb, D.card_radius as f32 - 2.0, FileDialog::fill(p));
    if !render_preview::tile(out, d, e, thumb) {
        let icon = f.icons.get(&e.mime, D.grid_icon);
        paint::icon_or(out, icon, fallback(e), p.text_dim, thumb, D.grid_icon);
    }
    if e.chosen && d.browser.multiple {
        let side = D.check_size as f32;
        paint::check(out, p, thumb.x + pad, thumb.y + pad + side / 2.0, true);
    }
    let tx = thumb.x + D.row_gap as f32;
    let room = thumb.w - 2.0 * D.row_gap as f32;
    let name_top = thumb.bottom() + pad;
    // Saving: files are there to lend a name, so they step back.
    let lend = e.hidden || (d.purpose == Purpose::Save && !e.dir);
    let ink = if lend { p.text_dim } else { p.text };
    let name = names.fit(d.browser.generation, &e.name, room, D.body_size);
    text(out, name, D.body_size, tx, name_top, ink);
    let size_top = name_top + line_height(D.body_size);
    text(out, &e.amount, D.caption_size, tx, size_top, p.text_dim);
}

/// A thin bar at the right of the files when they are taller than it.
pub fn scrollbar(out: &mut PixmapMut, dialog: &Dialog, style: &Style) {
    let c = &dialog.content;
    let max = c.max_scroll();
    if max <= 0.0 {
        return;
    }
    let vp = c.viewport;
    let w = D.scrollbar_width as f32;
    let h = (vp.h * vp.h / c.height).max(D.row_height as f32);
    let y = vp.y + (vp.h - h) * (dialog.scroll / max);
    let bar = Rect::new(vp.right() + (D.card_pad as f32 - w) / 2.0, y, w, h);
    round_fill(out, bar, w / 2.0, FileDialog::selected(style.palette));
}

/// The facts card: the focused item's icon, name, type and facts, and
/// how many are chosen.
pub fn facts(out: &mut PixmapMut, dialog: &Dialog, frame: &Frame<'_>) {
    let p = frame.style.palette;
    let t = &dialog.texts;
    let r = dialog.layout.facts;
    let pad = D.grid_pad as f32;
    let inner = Rect::new(r.x + pad, r.y + pad, r.w - 2.0 * pad, r.h - 2.0 * pad);
    let thumb = match render_preview::facts_box(out, dialog, p, inner) {
        Some(r) => r,
        None => {
            let thumb = Rect::new(
                inner.x,
                inner.y,
                inner.w,
                D.thumb_height as f32 + D.grid_pad as f32 * 2.0,
            );
            round_fill(out, thumb, D.card_radius as f32 - 2.0, FileDialog::fill(p));
            let folder_there = dialog.browser.focused().filter(|e| e.dir);
            if let (Some((_, true)), Some(e)) = (&t.facts_mime, folder_there) {
                let high = D.grid_icon as f32;
                let x = thumb.x + (thumb.w - picture::width(high)) / 2.0;
                folder(out, p, e.theme, high, x, thumb.middle());
            } else {
                let icon = t
                    .facts_mime
                    .as_ref()
                    .and_then(|(mime, _)| frame.icons.get(mime, D.grid_icon));
                let symbol_of = match &t.facts_mime {
                    Some((_, false)) => Symbol::Document,
                    _ => Symbol::Folder,
                };
                paint::icon_or(out, icon, symbol_of, p.text_dim, thumb, D.grid_icon);
            }
            thumb
        }
    };
    let mut y = thumb.bottom() + D.content_gap as f32;
    text_fit(
        out,
        &t.facts_title,
        D.body_size,
        inner.x,
        y,
        inner.w,
        p.text,
    );
    y += line_height(D.body_size);
    text_fit(
        out,
        &t.facts_kind,
        D.caption_size,
        inner.x,
        y,
        inner.w,
        p.text_dim,
    );
    y += line_height(D.caption_size) + D.button_gap as f32;
    let fact_h = D.fact_height as f32;
    for (label, value) in &t.facts {
        hairline(out, inner.x, y, inner.w, FileDialog::selected(p));
        let row = Rect::new(inner.x, y, inner.w, fact_h);
        let top = top_in(row, D.small_size);
        text(out, label, D.small_size, inner.x, top, p.text_dim);
        let w = niwoe_ui::measure_text(value, D.small_size).0 as f32;
        let room =
            inner.w - niwoe_ui::measure_text(label, D.small_size).0 as f32 - D.button_gap as f32;
        let vx = inner.right() - w.min(room);
        text_fit(out, value, D.small_size, vx, top, room, p.text);
        y += fact_h;
    }
    if !t.summary.is_empty() {
        let row = Rect::new(inner.x, inner.bottom() - fact_h, inner.w, fact_h);
        hairline(out, inner.x, row.y, inner.w, FileDialog::selected(p));
        let top = top_in(row, D.caption_size);
        text_fit(
            out,
            &t.summary,
            D.caption_size,
            inner.x,
            top,
            inner.w,
            p.text_dim,
        );
    }
}

fn hairline(out: &mut PixmapMut, x: f32, y: f32, w: f32, color: Color) {
    if let Some(line) = rounded(x, y, w, 1.0, 0.0) {
        fill(out, &line, color);
    }
}
