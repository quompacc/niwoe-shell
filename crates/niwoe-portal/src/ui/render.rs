//! Drawing one window into its shared-memory buffer: "Öffnen mit" (board 07): the file, the programs (recommended,
//! others, all), the store card, the switch "Immer … verwenden", the
//! footer; without a fitting program the note, store offers with
//! t!("Install") and "Trotzdem öffnen mit". Pure, no Wayland.

use niwoe_i18n::{mark, t, tr};
use niwoe_scene::draw::{fill, line_height, rounded, symbol, text};
use niwoe_scene::Style;
use niwoe_tokens::{FileDialog, Hub};
use niwoe_ui::{effect::Symbol, scale};
use tiny_skia::{Pixmap, PixmapMut};

use super::chooser::{Chooser, Item, OPEN};
use super::dialog::{Dialog, CANCEL};
use super::layout::{Rect, Target};
use super::paint::{self, round_fill, state_fill, text_fit};
use crate::icons::Icons;

const D: FileDialog = FileDialog::DEFAULT;
/// What a frame needs besides the dialog.
pub struct Frame<'a> {
    pub style: &'a Style,
    pub icons: &'a Icons,
    /// The ground of every window ([`niwoe_tokens::WindowBar::ground`]).
    pub ground: niwoe_tokens::Color,
}

const AFTER_INSTALL: &str = mark!("The file opens by itself after the installation.");

/// Two lines (name, note) beside a mark, centred in `r` from `x`.
fn two_lines(out: &mut PixmapMut, style: &Style, x: f32, r: Rect, first: &str, second: &str) {
    let p = style.palette;
    let (h1, h2) = (line_height(D.body_size), line_height(D.small_size));
    let both = if second.is_empty() { h1 } else { h1 + h2 };
    let top = r.y + (r.h - both) / 2.0;
    let room = r.right() - x - D.row_pad as f32;
    text_fit(out, first, D.body_size, x, top, room, p.text);
    if !second.is_empty() {
        text_fit(out, second, D.small_size, x, top + h1, room, p.text_dim);
    }
}

fn caps(out: &mut PixmapMut, style: &Style, r: Rect, label: &str) {
    let top = r.y + D.caps_above as f32;
    text(out, label, D.caps_size, 0.0, top, style.palette.text_dim);
}

/// A link line with a symbol after it ("Alle Programme zeigen ⌄").
fn link(out: &mut PixmapMut, style: &Style, r: Rect, label: &str, after: Symbol, hover: bool) {
    let p = style.palette;
    let x = D.nav_pad as f32;
    if hover {
        round_fill(out, r, D.row_radius as f32, FileDialog::fill(p));
    }
    let top = r.y + (r.h - line_height(D.body_size)) / 2.0;
    text(out, label, D.body_size, x, top, p.accent);
    let w = niwoe_ui::measure_text(label, D.body_size).0 as f32;
    let s = D.crumb_icon;
    symbol(
        out,
        after,
        p.accent,
        s,
        x + w + D.row_gap as f32 * 2.0,
        r.middle(),
    );
}

/// The scrolled list, drawn into `out` (the list's own canvas).
fn list(out: &mut PixmapMut, dialog: &Dialog, frame: &Frame<'_>) {
    let c = &dialog.chooser;
    let style = frame.style;
    let p = style.palette;
    let Some(d) = c.data.as_ref() else { return };
    let any = d.any();
    let mark = D.app_mark_small as f32;
    let pad = D.row_pad as f32;
    for &(item, r) in &c.items {
        let r = Rect::new(r.x, r.y - c.scroll, r.w, r.h);
        if r.bottom() < 0.0 || r.y > c.area.h {
            continue;
        }
        let row = Rect::new(r.x, r.y, r.w, r.h - D.row_gap as f32);
        match item {
            Item::Caps(label) => caps(out, style, r, label),
            Item::Program(i) => {
                let Some(prog) = c.program(i) else { continue };
                let chosen = c.selected == Some(i);
                let hover = dialog.hover == Target::App(i);
                let pressed = dialog.pressed == Target::App(i);
                if let Some(fill) = state_fill(p, chosen, hover, pressed) {
                    round_fill(out, row, D.row_radius as f32, fill);
                }
                if chosen {
                    paint::focus_ring(out, p, row, D.row_radius as f32);
                }
                let mut x = row.x + pad;
                if any {
                    paint::check(out, p, x, row.middle(), chosen);
                    x += D.check_size as f32 + pad;
                }
                let m = Rect::new(x, row.middle() - mark / 2.0, mark, mark);
                paint::mark(out, style, prog.icon.as_deref(), &prog.name, m);
                two_lines(out, style, m.right() + pad, row, &prog.name, &prog.note);
            }
            Item::ShowAll => {
                let hover = dialog.hover == Target::ShowAll;
                link(
                    out,
                    style,
                    r,
                    t!("Show all apps"),
                    Symbol::ChevronDown,
                    hover,
                );
            }
            Item::MoreStore => {
                let hover = dialog.hover == Target::StoreLink;
                link(
                    out,
                    style,
                    r,
                    t!("Continue in the store"),
                    Symbol::ArrowRight,
                    hover,
                );
            }
            Item::StoreCard => {
                let hover = dialog.hover == Target::StoreLink;
                let back = state_fill(p, false, hover, dialog.pressed == Target::StoreLink);
                round_fill(
                    out,
                    r,
                    D.card_radius as f32,
                    back.unwrap_or(FileDialog::fill(p)),
                );
                let m = Rect::new(r.x + pad * 1.5, r.middle() - mark / 2.0, mark, mark);
                round_fill(
                    out,
                    m,
                    Hub::DEFAULT.icon_box_radius as f32,
                    FileDialog::selected(p),
                );
                let s = D.crumb_icon + 2;
                symbol(
                    out,
                    Symbol::Store,
                    p.accent,
                    s,
                    m.x + (mark - s as f32) / 2.0,
                    m.middle(),
                );
                let inner = Rect::new(r.x, r.y, r.w - pad * 2.0 - s as f32, r.h);
                two_lines(
                    out,
                    style,
                    m.right() + pad * 1.5,
                    inner,
                    t!("Search the store"),
                    &c.lines.store,
                );
                symbol(
                    out,
                    Symbol::ArrowRight,
                    p.accent,
                    s,
                    r.right() - pad * 1.5 - s as f32,
                    r.middle(),
                );
            }
            Item::Info => {
                let card = Rect::new(r.x, r.y, r.w, r.h - D.row_gap as f32);
                round_fill(out, card, D.card_radius as f32, FileDialog::fill(p));
                let s = D.crumb_icon;
                symbol(
                    out,
                    Symbol::Info,
                    p.accent,
                    s,
                    card.x + pad * 1.5,
                    card.middle(),
                );
                let x = card.x + pad * 3.0 + s as f32;
                two_lines(
                    out,
                    style,
                    x,
                    card,
                    t!("No app installed for this file type."),
                    &c.lines.info,
                );
            }
            Item::Offer(i) => {
                let Some(offer) = d.store.get(i) else {
                    continue;
                };
                let busy = c.installing.as_ref().filter(|x| x.offer == i);
                let focused = c.selected.is_none() && c.offer == i;
                if focused {
                    round_fill(out, row, D.row_radius as f32, FileDialog::fill(p));
                    paint::focus_ring(out, p, row, D.row_radius as f32);
                }
                let m = Rect::new(row.x + pad, row.middle() - mark / 2.0, mark, mark);
                paint::mark(out, style, offer.icon.as_deref(), &offer.name, m);
                let pill = Chooser::pill_of(r);
                let (second, label): (&str, &str) = match busy {
                    Some(x) if x.error.is_some() => (&x.line, t!("Again")),
                    Some(x) if x.done => (&x.line, t!("Opening …")),
                    Some(x) => (&x.line, ""),
                    None => (&offer.summary, t!("Install")),
                };
                let text_room = Rect::new(row.x, row.y, pill.x - row.x, row.h);
                two_lines(out, style, m.right() + pad, text_room, &offer.name, second);
                match busy {
                    Some(x) if x.error.is_none() && !x.done => {
                        // The progress as a thin bar in the pill's place.
                        let bar = Rect::new(pill.x, pill.middle() - 2.0, pill.w, 4.0);
                        round_fill(out, bar, 2.0, FileDialog::selected(p));
                        let done = Rect::new(bar.x, bar.y, bar.w * x.fraction as f32, bar.h);
                        round_fill(out, done, 2.0, p.accent);
                    }
                    _ => {
                        let hover = dialog.hover == Target::Offer(i);
                        let pressed = dialog.pressed == Target::Offer(i);
                        paint::pill(out, p, pill, label, focused, true, hover, pressed);
                    }
                }
            }
        }
    }
}

/// Render into `pixels` (logical `width`×`height` at the current scale, BGRA
/// premultiplied as `wl_shm` ARGB8888 wants it). `scratch` holds the
/// scrolled list.
pub fn render(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    dialog: &Dialog,
    frame: &Frame<'_>,
    scratch: &mut Option<Pixmap>,
) {
    let n = scale::canvas_bytes(width, height);
    let Some(buf) = pixels.get_mut(..n) else {
        return;
    };
    buf.fill(0);
    let Some(mut out) = scale::canvas(buf, width, height) else {
        return;
    };
    let (w, h) = (width as f32, height as f32);
    if let Some(ground) = rounded(0.0, 0.0, w, h, D.corner_radius as f32) {
        fill(&mut out, &ground, frame.ground);
    }
    draw(&mut out, dialog, frame, scratch);
    niwoe_scene::kit::swap_channels(&mut pixels[..n]);
}

fn draw(out: &mut PixmapMut, dialog: &Dialog, frame: &Frame<'_>, scratch: &mut Option<Pixmap>) {
    let c = &dialog.chooser;
    let style = frame.style;
    let p = style.palette;
    let l = &dialog.layout;
    let pad = D.pad as f32;
    let top = (l.title.h - line_height(D.title_size)) / 2.0;
    text_fit(
        out,
        &dialog.title,
        D.title_size,
        pad,
        top,
        l.close.x - pad,
        p.text,
    );
    let hover = dialog.hover == Target::Close;
    if let Some(color) = state_fill(p, false, hover, dialog.pressed == Target::Close) {
        round_fill(out, l.close, l.close.w / 2.0, color);
    }
    let ink = if hover { p.text } else { p.text_dim };
    niwoe_scene::kit::sign_in(out, Symbol::Close, ink, D.close_icon_size, l.close);

    // The file: its type's icon, name, type and the app it comes from.
    let f = c.file_row;
    let mark = D.app_mark_small as f32 + D.row_gap as f32 * 2.0;
    let m = Rect::new(f.x, f.middle() - mark / 2.0, mark, mark);
    round_fill(
        out,
        m,
        Hub::DEFAULT.icon_box_radius as f32,
        FileDialog::fill(p),
    );
    let icon = frame.icons.get(&c.mime, D.list_icon);
    crate::icons::draw(out, icon, Symbol::Document, p.text, m, D.list_icon);
    let kind = c.data.as_ref().map_or(c.mime.as_str(), |d| d.kind.as_str());
    let second = c.lines.file.as_str();
    let name = if c.file_name.is_empty() {
        kind
    } else {
        c.file_name.as_str()
    };
    two_lines(
        out,
        style,
        m.right() + D.row_pad as f32 * 1.5,
        f,
        name,
        second,
    );

    // The list on its own canvas, so rows cut at its edges.
    paint::clipped(out, scratch, c.area, |canvas| {
        list(canvas, dialog, frame);
    });

    // "Immer für … verwenden".
    let any = c.data.as_ref().is_some_and(|d| d.any());
    if any && c.toggle.h > 0.0 {
        let t = c.toggle;
        paint::switch(out, p, t.x, t.middle(), c.always);
        let x = t.x + D.toggle_width as f32 + D.card_pad as f32 * 1.5;
        let l = &c.lines;
        two_lines(out, style, x, t, &l.always, "");
    }

    // The footer.
    let line = c.footer;
    round_fill(
        out,
        Rect::new(line.x, line.y, line.w, 1.0),
        0.0,
        FileDialog::selected(p),
    );
    if !any {
        let top = line.middle() - line_height(D.small_size) / 2.0;
        text_fit(
            out,
            tr(AFTER_INSTALL),
            D.small_size,
            pad,
            top,
            c.cancel.x - pad * 2.0,
            p.text_dim,
        );
    }
    let hover = |t| dialog.hover == t;
    let pressed = |t| dialog.pressed == t;
    paint::pill(
        out,
        p,
        c.cancel,
        tr(CANCEL),
        false,
        true,
        hover(Target::Cancel),
        pressed(Target::Cancel),
    );
    if c.accept.w > 0.0 {
        let on = c.selected.is_some();
        let (h, pr) = (hover(Target::Accept), pressed(Target::Accept));
        paint::pill(out, p, c.accept, tr(OPEN), true, on, h, pr);
    }
}
