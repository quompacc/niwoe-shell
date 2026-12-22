//! Drawing the search (board 03): the field in the toolbar, the scope row
//! over the hits, names with the found part in the accent and their
//! folder below, the hints while searching, and the context menu of a
//! folder (its bookmark).

use niwoe_i18n::{mark, t, tr};
use niwoe_scene::draw::{line_height, rounded, stroke, symbol, text};
use niwoe_scene::Style;
use niwoe_tokens::{Color, FileDialog, Palette};
use niwoe_ui::effect::Symbol;
use tiny_skia::PixmapMut;

use super::crumbs::place_name;
use super::dialog::Dialog;
use super::layout::{Rect, Target};
use super::paint::{self, round_fill, state_fill, text_fit};
use super::render_save::field_text;
use super::search::{here_label, HOME_SCOPE};
use crate::files::browser::View;
use crate::files::Entry;

const D: FileDialog = FileDialog::DEFAULT;

type Hint = (&'static [&'static str], &'static str);
const SEARCH_HINTS: [Hint; 4] = [
    (&["↓"], mark!("To the first result")),
    (&["Enter"], mark!("Open")),
    (&["Alt", "Enter"], mark!("Show folder")),
    (&["Esc"], mark!("Clear search")),
];
const RECENT_HINTS: [Hint; 3] = [
    (&["Enter"], mark!("Open")),
    (&["Alt", "Enter"], mark!("Show folder")),
    (&["Esc"], mark!("Cancel")),
];

/// The field in the toolbar ("In „X“ suchen").
pub fn field(out: &mut PixmapMut, dialog: &Dialog, style: &Style) {
    let r = dialog.layout.search;
    if r.w <= 0.0 {
        return;
    }
    let p = style.palette;
    let search = dialog.search.as_ref();
    let focus = search.is_some_and(|s| s.focus) && dialog.location.is_none();
    let hover = dialog.hover == Target::Search;
    let back = state_fill(p, false, hover && !focus, false).unwrap_or(FileDialog::fill(p));
    round_fill(out, r, r.h / 2.0, back);
    if focus {
        paint::focus_ring(out, p, r, r.h / 2.0);
    }
    let icon_x = r.x + D.row_pad as f32;
    symbol(
        out,
        Symbol::Search,
        p.text_dim,
        D.crumb_icon,
        icon_x,
        r.middle(),
    );
    let x = dialog.search_text_x();
    let typed = search.map_or("", |s| s.field.text.as_str());
    let mut room = r.right() - x - D.row_pad as f32;
    if !typed.is_empty() {
        let hint = t!("Esc clears");
        let w = niwoe_ui::measure_text(hint, D.caption_size).0 as f32;
        let top = r.y + (r.h - line_height(D.caption_size)) / 2.0;
        text(
            out,
            hint,
            D.caption_size,
            r.right() - D.row_pad as f32 - w,
            top,
            p.text_dim,
        );
        room -= w + D.card_pad as f32;
    }
    match search {
        Some(s) if !typed.is_empty() || focus => {
            field_text(out, p, &s.field, x, r.middle(), room, focus);
        }
        _ => {
            let dir = search.map_or(&dialog.browser.dir, |s| &s.dir);
            let label = t!("Search in “{name}”", name = place_name(dir, dialog.home()));
            let top = r.y + (r.h - line_height(D.body_size)) / 2.0;
            text_fit(out, &label, D.body_size, x, top, room, p.text_dim);
        }
    }
}

/// The scope pills and the count over the hits.
pub fn scope(out: &mut PixmapMut, dialog: &Dialog, style: &Style) {
    let [home, here] = dialog.scope;
    if home.w <= 0.0 {
        return;
    }
    let p = style.palette;
    let Some(s) = dialog.search.as_ref() else {
        return;
    };
    let here_text = here_label(&s.dir, dialog.home());
    for (r, wide, label) in [
        (home, true, tr(HOME_SCOPE)),
        (here, false, here_text.as_str()),
    ] {
        if r.w <= 0.0 {
            continue;
        }
        let t = Target::Scope(wide);
        let on = s.wide == wide;
        let back = state_fill(p, on, dialog.hover == t, dialog.pressed == t)
            .unwrap_or(FileDialog::fill(p));
        round_fill(out, r, r.h / 2.0, back);
        let mut x = r.x + D.button_pad as f32;
        if wide {
            symbol(out, Symbol::Home, p.text, D.crumb_icon, x, r.middle());
            x += D.crumb_icon as f32 + D.card_pad as f32;
        }
        let ink = if on { p.text } else { p.text_dim };
        let top = r.y + (r.h - line_height(D.small_size)) / 2.0;
        text(out, label, D.small_size, x, top, ink);
    }
    let count = dialog.scope_count();
    let row_right = dialog.content.viewport.right();
    let w = niwoe_ui::measure_text(&count, D.caption_size).0 as f32;
    let top = home.y + (home.h - line_height(D.caption_size)) / 2.0;
    text(
        out,
        &count,
        D.caption_size,
        row_right - D.row_pad as f32 - w,
        top,
        p.text_dim,
    );
}

/// The search's or the recent files' hints; false when neither shows.
pub fn hints(out: &mut PixmapMut, p: Palette, dialog: &Dialog) -> bool {
    let r = dialog.layout.hints;
    match dialog.browser.view {
        View::Search { .. } => paint::hints(out, p, r, &SEARCH_HINTS),
        View::Recent => paint::hints(out, p, r, &RECENT_HINTS),
        View::Folder => return false,
    }
    true
}

/// A row's name and, for hits and recent files, its folder below. `cut`
/// is the name as it fits; the found part is drawn in the accent unless
/// the cut took it.
#[allow(clippy::too_many_arguments)]
pub fn name(
    out: &mut PixmapMut,
    p: Palette,
    e: &Entry,
    cut: &str,
    x: f32,
    r: Rect,
    room: f32,
    ink: Color,
) {
    let size = D.body_size;
    let two = !e.place.is_empty();
    let name_h = line_height(size);
    let total = if two {
        name_h + line_height(D.caption_size)
    } else {
        name_h
    };
    let top = r.y + (r.h - total) / 2.0;
    match e.hit {
        // A cut name keeps its start, so a hit there is still marked.
        Some((a, b)) if e.name.get(..b as usize).is_some_and(|s| cut.starts_with(s)) => {
            let (a, b) = (a as usize, b as usize);
            let w = |s: &str| niwoe_ui::measure_text(s, size).0 as f32;
            text(out, &cut[..a], size, x, top, ink);
            let xa = x + w(&cut[..a]);
            text(out, &cut[a..b], size, xa, top, p.accent);
            text(out, &cut[b..], size, x + w(&cut[..b]), top, ink);
        }
        _ => text(out, cut, size, x, top, ink),
    }
    if two {
        let y = top + name_h;
        text_fit(out, &e.place, D.caption_size, x, y, room, p.text_dim);
    }
}

/// The context menu: one row to add or take out a bookmark.
pub fn context(out: &mut PixmapMut, dialog: &Dialog, style: &Style) {
    let Some(c) = dialog.context.as_ref() else {
        return;
    };
    let p = style.palette;
    let pad = D.card_pad as f32;
    let r = c.row;
    let card = Rect::new(r.x - pad, r.y - pad, r.w + 2.0 * pad, r.h + 2.0 * pad);
    let raised = niwoe_tokens::Elevation::ISLAND;
    paint::shadow(out, card, D.card_radius as f32, raised, style.light);
    round_fill(out, card, D.card_radius as f32, p.surface_alt);
    if let Some(edge) = rounded(
        card.x + 0.5,
        card.y + 0.5,
        card.w - 1.0,
        card.h - 1.0,
        D.card_radius as f32,
    ) {
        stroke(out, &edge, FileDialog::selected(p), 1.0);
    }
    let t = Target::Context;
    if let Some(color) = state_fill(p, false, dialog.hover == t, dialog.pressed == t) {
        round_fill(out, r, D.nav_radius as f32, color);
    }
    let x = r.x + D.nav_pad as f32;
    symbol(
        out,
        Symbol::Bookmark,
        p.text,
        D.crumb_icon + 2,
        x,
        r.middle(),
    );
    let label = if c.adds {
        t!("Add bookmark")
    } else {
        t!("Remove bookmark")
    };
    let tx = x + (D.crumb_icon + 2) as f32 + D.card_pad as f32;
    let top = r.y + (r.h - line_height(D.body_size)) / 2.0;
    text_fit(out, label, D.body_size, tx, top, r.right() - tx, p.text);
}
