//! Drawing the parts of saving and choosing a folder (boards 04, 05, 06)
//! and the states of board 09: the name row with the type pill, "Neuer
//! Ordner", the row of a folder being named, the target's facts, the fix
//! in the note, a state instead of the files, the question before
//! overwriting.

use niwoe_i18n::{mark, t, tr};
use niwoe_scene::draw::{line_height, symbol, text, text_centered};
use niwoe_scene::Style;
use niwoe_tokens::{Color, Elevation, FileDialog, Palette};
use niwoe_ui::effect::Symbol;
use tiny_skia::PixmapMut;

use super::confirm::{CANCEL, KEEP, LABELS, REPLACE};
use super::dialog::{Dialog, Purpose};
use super::field::Field;
use super::layout::{Rect, Target};
use super::paint::{self, round_fill, state_fill, text_fit, text_in};
use super::save::NEW_FOLDER;

const D: FileDialog = FileDialog::DEFAULT;

type Hint = (&'static [&'static str], &'static str);
const SAVE_HINTS: [Hint; 4] = [
    (&["Enter"], mark!("Save")),
    (&["Tab"], mark!("To the list")),
    (&[mark!("Ctrl"), mark!("Shift"), "N"], mark!("New folder")),
    (&["Esc"], mark!("Cancel")),
];
const FOLDER_HINTS: [Hint; 4] = [
    (&["Enter"], mark!("Open folder")),
    (&[mark!("Ctrl"), "Enter"], mark!("Select")),
    (&[mark!("Backspace##short")], mark!("One level up")),
    (&["Esc"], mark!("Cancel")),
];

/// The hints of saving and choosing a folder; false for opening.
pub fn hints(out: &mut PixmapMut, p: Palette, dialog: &Dialog) -> bool {
    let r = dialog.layout.hints;
    match dialog.purpose {
        Purpose::Open => return false,
        // Without mark!("New folder") (read only), without its hint.
        Purpose::Save if dialog.layout.new_folder.w <= 0.0 => {
            let hints = [SAVE_HINTS[0], SAVE_HINTS[1], SAVE_HINTS[3]];
            paint::hints(out, p, r, &hints)
        }
        Purpose::Save => paint::hints(out, p, r, &SAVE_HINTS),
        Purpose::Folder | Purpose::SaveMany(_) => paint::hints(out, p, r, &FOLDER_HINTS),
    }
    true
}

/// A text field's text from `x` with selection and, when `caret`, the
/// caret; centred on `middle`.
#[allow(clippy::too_many_arguments)]
pub(super) fn field_text(
    out: &mut PixmapMut,
    p: Palette,
    f: &Field,
    x: f32,
    middle: f32,
    room: f32,
    caret: bool,
) {
    let size = D.body_size;
    let h = line_height(size);
    let top = middle - h / 2.0;
    let width = |end: usize| niwoe_ui::measure_text(&f.text[..end], size).0 as f32;
    let first = f.first(room, size);
    let hidden = f.hidden.get();
    let x0 = x;
    let x = x - hidden;
    let (a, b) = f.selection();
    let a = a.max(first);
    if a < b && caret {
        let (from, to) = (x + width(a), (x + width(b)).min(x0 + room));
        let mark = Rect::new(from - 1.0, top, to - from + 2.0, h);
        round_fill(out, mark, D.row_gap as f32, paint_mark(p));
    }
    text_fit(out, &f.text[first..], size, x0, top, room, p.text);
    if caret {
        // Just left of the next letter, so a dot stays visible.
        let cx = (x + width(f.caret) - 1.5).min(x0 + room);
        round_fill(out, Rect::new(cx, top, 1.5, h), 0.0, p.text);
    }
}

/// The fill of selected text: the accent, soft.
fn paint_mark(p: Palette) -> Color {
    Color {
        a: niwoe_tokens::Hub::DEFAULT.accent_alpha,
        ..p.accent
    }
}

/// t!("Name"), the field and the type pill.
pub fn name_row(out: &mut PixmapMut, dialog: &Dialog, style: &Style) {
    let r = dialog.name_rect;
    if r.w <= 0.0 {
        return;
    }
    let p = style.palette;
    let row = dialog.layout.name_row;
    text_in(out, t!("Name"), D.body_size, row, 0.0, p.text_dim);
    round_fill(out, r, r.h / 2.0, FileDialog::fill(p));
    let focused = dialog.name_focus
        && dialog.confirm.is_none()
        && dialog.location.is_none()
        && dialog.new_folder.is_none();
    if focused {
        paint::focus_ring(out, p, r, r.h / 2.0);
    }
    let icon_x = r.x + D.row_pad as f32;
    symbol(
        out,
        Symbol::Pencil,
        p.text_dim,
        D.name_icon,
        icon_x,
        r.middle(),
    );
    let x = dialog.name_text_x();
    field_text(
        out,
        p,
        &dialog.name,
        x,
        r.middle(),
        r.right() - x - D.row_pad as f32,
        focused,
    );
    let k = dialog.kind_rect;
    if k.w > 0.0 {
        let open = dialog.menu.is_some();
        let back = state_fill(
            p,
            open,
            dialog.hover == Target::Kind,
            dialog.pressed == Target::Kind,
        )
        .unwrap_or(FileDialog::fill(p));
        round_fill(out, k, k.h / 2.0, back);
        let pad = D.button_pad as f32;
        let icon = D.crumb_icon;
        symbol(
            out,
            Symbol::Document,
            p.text,
            icon + 2,
            k.x + pad,
            k.middle(),
        );
        let tx = k.x + pad + (icon + 2) as f32 + D.card_pad as f32;
        let room = k.right() - pad - icon as f32 - D.card_pad as f32 - tx;
        let top = k.y + (k.h - line_height(D.body_size)) / 2.0;
        text_fit(
            out,
            &dialog.texts.filter,
            D.body_size,
            tx,
            top,
            room,
            p.text,
        );
        let cx = k.right() - pad - icon as f32;
        symbol(out, Symbol::ChevronDown, p.text_dim, icon, cx, k.middle());
    }
}

/// mark!("New folder") in the toolbar.
pub fn new_folder_button(out: &mut PixmapMut, dialog: &Dialog, style: &Style) {
    let r = dialog.layout.new_folder;
    if r.w <= 0.0 {
        return;
    }
    let p = style.palette;
    let t = Target::NewFolder;
    let back =
        state_fill(p, false, dialog.hover == t, dialog.pressed == t).unwrap_or(FileDialog::fill(p));
    round_fill(out, r, r.h / 2.0, back);
    let x = r.x + D.button_pad as f32;
    symbol(out, Symbol::FolderPlus, p.text, D.crumb_icon, x, r.middle());
    let dx = D.button_pad as f32 + D.crumb_icon as f32 + D.card_pad as f32;
    text_in(out, tr(NEW_FOLDER), D.body_size, r, dx, p.text);
}

/// The row of a folder being named, above the files.
pub fn new_folder_row(out: &mut PixmapMut, dialog: &Dialog, style: &Style) {
    let (Some(f), r) = (dialog.new_folder.as_ref(), dialog.content.lead) else {
        return;
    };
    let p = style.palette;
    let radius = D.row_radius as f32;
    round_fill(out, r, radius, FileDialog::selected(p));
    paint::focus_ring(out, p, r, radius);
    let cols = &dialog.columns;
    let icon = D.list_icon;
    let ix = r.x + cols.icon_x + (D.icon_slot as f32 - icon as f32) / 2.0;
    symbol(out, Symbol::FolderPlus, p.accent, icon, ix, r.middle());
    let x = r.x + cols.name_x;
    let room = cols.name_w.max(r.w / 3.0);
    field_text(out, p, f, x, r.middle(), room, true);
    let note = dialog
        .new_folder_error
        .as_deref()
        .unwrap_or(t!("Enter creates, Esc cancels"));
    let ink = if dialog.new_folder_error.is_some() {
        p.error
    } else {
        p.text_dim
    };
    let nx = x + room + D.content_gap as f32;
    let top = r.y + (r.h - line_height(D.small_size)) / 2.0;
    text_fit(
        out,
        note,
        D.small_size,
        nx,
        top,
        r.right() - D.row_pad as f32 - nx,
        ink,
    );
}

/// The fix at the end of the note ("Vorschlag nehmen").
pub fn fix(out: &mut PixmapMut, dialog: &Dialog, style: &Style) {
    let r = dialog.fix_rect;
    let Some((label, _)) = dialog.trouble.as_ref().and_then(|t| t.fix.as_ref()) else {
        return;
    };
    if r.w <= 0.0 {
        return;
    }
    let p = style.palette;
    let t = Target::Suggest;
    let (hover, pressed) = (dialog.hover == t, dialog.pressed == t);
    let base = if hover || pressed {
        p.accent
    } else {
        paint_mark(p)
    };
    round_fill(out, r, r.h / 2.0, base);
    let ink = if hover || pressed {
        p.on_accent()
    } else {
        p.accent
    };
    let top = r.y + (r.h - line_height(D.small_size)) / 2.0;
    text_centered(out, label, D.small_size, r.x + r.w / 2.0, top, ink);
}

/// A state in place of the files.
pub fn hold(out: &mut PixmapMut, dialog: &Dialog, style: &Style) {
    let Some(h) = dialog.hold.as_ref() else {
        return;
    };
    let p = style.palette;
    round_fill(out, h.tile, D.card_radius as f32, FileDialog::selected(p));
    let ink = if h.warn { p.error } else { p.accent };
    let s = D.state_icon;
    let ix = h.tile.x + (h.tile.w - s as f32) / 2.0;
    symbol(out, h.icon, ink, s, ix, h.tile.middle());
    let mid = h.tile.x + h.tile.w / 2.0;
    text_centered(out, &h.title, D.title_size, mid, h.title_y, p.text);
    let lh = line_height(D.small_size);
    for (i, line) in h.lines.iter().enumerate() {
        let y = h.lines_y + i as f32 * lh;
        text_centered(out, line, D.small_size, mid, y, p.text_dim);
    }
    for (i, (r, (label, _))) in h.rects.iter().zip(&h.buttons).enumerate() {
        let t = Target::Fix(i);
        let hover = dialog.hover == t;
        paint::pill(out, p, *r, label, false, true, hover, dialog.pressed == t);
    }
}

/// The target's facts while saving or choosing a folder.
pub fn target(out: &mut PixmapMut, dialog: &Dialog, style: &Style) {
    let Some(f) = dialog.texts.target.as_ref() else {
        return;
    };
    let p = style.palette;
    let r = dialog.layout.facts;
    let pad = D.grid_pad as f32;
    let inner = Rect::new(r.x + pad, r.y + pad, r.w - 2.0 * pad, r.h - 2.0 * pad);
    text(out, f.caps, D.caps_size, inner.x, inner.y, p.text_dim);
    let mut y = inner.y + line_height(D.caps_size) + D.caps_below as f32 * 2.0;
    let slot = D.icon_slot as f32 + D.card_pad as f32;
    let tile = Rect::new(inner.x, y, slot, slot);
    round_fill(out, tile, D.row_radius as f32, FileDialog::selected(p));
    let icon = D.nav_icon + 4;
    let ix = tile.x + (slot - icon as f32) / 2.0;
    symbol(out, Symbol::Folder, p.accent, icon, ix, tile.middle());
    let tx = tile.right() + D.row_pad as f32;
    let room = inner.right() - tx;
    let name_top = tile.middle() - line_height(D.body_size);
    text_fit(out, &f.name, D.body_size, tx, name_top, room, p.text);
    text_fit(
        out,
        &f.path,
        D.caption_size,
        tx,
        tile.middle(),
        room,
        p.text_dim,
    );
    y = tile.bottom() + D.row_pad as f32;
    let fact_h = D.fact_height as f32;
    for (label, value, yes) in &f.rows {
        hairline(out, p, inner.x, y, inner.w);
        let row = Rect::new(inner.x, y, inner.w, fact_h);
        let top = row.y + (row.h - line_height(D.small_size)) / 2.0;
        text(out, label, D.small_size, inner.x, top, p.text_dim);
        let w = niwoe_ui::measure_text(value, D.small_size).0 as f32;
        let mut vx = inner.right() - w;
        let ink = match yes {
            Some(true) => p.success,
            Some(false) => p.error,
            None => p.text,
        };
        if let Some(ok) = yes {
            let s = D.crumb_icon;
            let sym = if *ok {
                Symbol::CheckCircle
            } else {
                Symbol::Lock
            };
            vx -= s as f32 + D.row_gap as f32;
            symbol(out, sym, ink, s, vx, row.middle());
            vx += s as f32 + D.row_gap as f32;
        }
        text(out, value, D.small_size, vx, top, ink);
        y += fact_h;
    }
    if !f.files.is_empty() {
        y += D.row_pad as f32;
        let caps = t!("FILES · {count}", count = f.files.len());
        text(out, &caps, D.caps_size, inner.x, y, p.text_dim);
        y += line_height(D.caps_size) + D.caps_below as f32;
        let lh = line_height(D.small_size) + D.row_gap as f32;
        let bottom = inner.bottom() - fact_h * 1.5;
        for (name, clash) in &f.files {
            if y + lh > bottom {
                text(out, "…", D.small_size, inner.x, y, p.text_dim);
                break;
            }
            let ink = if *clash { p.warning } else { p.text };
            let mark_w = if *clash {
                let w = niwoe_ui::measure_text("vorhanden", D.caption_size).0 as f32;
                text(
                    out,
                    "vorhanden",
                    D.caption_size,
                    inner.right() - w,
                    y + 1.0,
                    p.warning,
                );
                w + D.row_pad as f32
            } else {
                0.0
            };
            text_fit(out, name, D.small_size, inner.x, y, inner.w - mark_w, ink);
            y += lh;
        }
    }
    if !f.foot.is_empty() {
        let lines = super::hold::wrap(&f.foot, D.caption_size, inner.w);
        let lh = line_height(D.caption_size);
        let top = inner.bottom() - lh * lines.len() as f32;
        hairline(out, p, inner.x, top - D.row_pad as f32, inner.w);
        for (i, line) in lines.iter().enumerate() {
            text(
                out,
                line,
                D.caption_size,
                inner.x,
                top + i as f32 * lh,
                p.text_dim,
            );
        }
    }
}

fn hairline(out: &mut PixmapMut, p: Palette, x: f32, y: f32, w: f32) {
    round_fill(out, Rect::new(x, y, w, 1.0), 0.0, FileDialog::selected(p));
}

/// The question before overwriting, over a veil.
pub fn confirm(out: &mut PixmapMut, dialog: &Dialog, style: &Style) {
    let Some(c) = dialog.confirm.as_ref() else {
        return;
    };
    let p = style.palette;
    let l = &dialog.layout;
    let all = Rect::new(0.0, 0.0, l.width, l.height);
    round_fill(out, all, D.corner_radius as f32, FileDialog::veil(p));
    let radius = D.card_radius as f32;
    let edge = Rect::new(
        c.card.x - 1.0,
        c.card.y - 1.0,
        c.card.w + 2.0,
        c.card.h + 2.0,
    );
    paint::shadow(out, c.card, radius, Elevation::CARD, style.light);
    round_fill(out, edge, radius + 1.0, p.border);
    round_fill(out, c.card, radius, p.surface_alt);
    round_fill(out, c.icon, D.row_radius as f32, FileDialog::selected(p));
    let s = D.nav_icon;
    let ix = c.icon.x + (c.icon.w - s as f32) / 2.0;
    symbol(out, Symbol::Document, p.accent, s, ix, c.icon.middle());
    let tx = c.icon.right() + D.row_pad as f32;
    let room = c.card.right() - D.confirm_pad as f32 - tx;
    text_fit(out, &c.title, D.title_size, tx, c.title_y, room, p.text);
    let x = c.card.x + D.confirm_pad as f32;
    let lh = line_height(D.body_size);
    for (i, line) in c.head_lines.iter().enumerate() {
        text(out, line, D.body_size, x, c.head_y + i as f32 * lh, p.text);
    }
    let lh = line_height(D.small_size);
    for (i, line) in c.lines.iter().enumerate() {
        text(
            out,
            line,
            D.small_size,
            x,
            c.lines_y + i as f32 * lh,
            p.text_dim,
        );
    }
    for i in [REPLACE, CANCEL, KEEP] {
        let r = c.buttons[i];
        let t = Target::Confirm(i);
        let (hover, pressed) = (dialog.hover == t, dialog.pressed == t);
        if i == REPLACE {
            // "Ersetzen" speaks in the error colour.
            let back = state_fill(p, false, hover, pressed).unwrap_or(FileDialog::fill(p));
            round_fill(out, r, r.h / 2.0, back);
            let top = r.y + (r.h - line_height(D.body_size)) / 2.0;
            text_centered(
                out,
                tr(LABELS[i]),
                D.body_size,
                r.x + r.w / 2.0,
                top,
                p.error,
            );
        } else {
            paint::pill(out, p, r, tr(LABELS[i]), i == KEEP, true, hover, pressed);
        }
        if c.focus == i {
            paint::focus_ring(out, p, r, r.h / 2.0);
        }
    }
}
