//! The sidebar (draft boards 01/02): the app that asks, then the places
//! in groups (Orte, Lesezeichen, Geräte, Netz). Rows are laid out when the
//! places arrive or the size changes; drawing only reads them.

use niwoe_i18n::{mark, t, tr};
use niwoe_scene::draw::{fill, line_height, rounded, symbol, text};
use niwoe_scene::Style;
use niwoe_tokens::FileDialog;
use niwoe_ui::effect::Symbol;
use tiny_skia::PixmapMut;

use super::layout::{Rect, Target};
use super::paint;
use crate::files::places::{Kind, Place};
use crate::files::worker::App;

const D: FileDialog = FileDialog::DEFAULT;
pub const RECENT: &str = mark!("Recently used");

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Row {
    /// The app that asks (mark, name, t!("is waiting for a choice")).
    App(Rect),
    Caps(&'static str, Rect),
    /// mark!("Recently used"), after the home folder (opening only).
    Recent(Rect),
    Place(usize, Rect),
}

impl Row {
    fn rect(&self) -> Rect {
        match *self {
            Row::App(r) | Row::Caps(_, r) | Row::Recent(r) | Row::Place(_, r) => r,
        }
    }
}

/// The rows inside `inner` for `places`, with the app on top if known.
pub fn rows(inner: Rect, app: bool, recent: bool, places: &[Place]) -> Vec<Row> {
    let mut out = Vec::new();
    let mut y = inner.y;
    if app {
        let h = D.app_mark as f32;
        out.push(Row::App(Rect::new(inner.x, y, inner.w, h)));
        y += h + D.nav_gap as f32 * 3.0;
    }
    type Member = fn(Kind) -> bool;
    let groups: [(&'static str, Member); 4] = [
        (t!("PLACES"), |k| {
            !matches!(k, Kind::Bookmark | Kind::Device | Kind::Share)
        }),
        (t!("BOOKMARKS"), |k| k == Kind::Bookmark),
        (t!("DEVICES"), |k| k == Kind::Device),
        (t!("NETWORK"), |k| k == Kind::Share),
    ];
    let caps_h = line_height(D.caps_size);
    let row_h = D.nav_height as f32;
    for (label, member) in groups {
        let mut first = true;
        for (i, _) in places.iter().enumerate().filter(|(_, p)| member(p.kind)) {
            if first {
                y += D.caps_above as f32;
                out.push(Row::Caps(
                    label,
                    Rect::new(inner.x + D.nav_pad as f32, y, inner.w, caps_h),
                ));
                y += caps_h + D.caps_below as f32;
                first = false;
            }
            out.push(Row::Place(i, Rect::new(inner.x, y, inner.w, row_h)));
            y += row_h + D.nav_gap as f32;
            if recent && places[i].kind == Kind::Home {
                out.push(Row::Recent(Rect::new(inner.x, y, inner.w, row_h)));
                y += row_h + D.nav_gap as f32;
            }
        }
    }
    out
}

/// How far the rows can be scrolled: what is below `inner`.
pub fn most(rows: &[Row], inner: Rect) -> f32 {
    let end = rows.last().map_or(inner.y, |row| row.rect().bottom());
    (end - inner.bottom()).max(0.0)
}

/// The rows moved up by `by`.
pub fn shift(rows: &mut [Row], by: f32) {
    for row in rows {
        match row {
            Row::App(r) | Row::Caps(_, r) | Row::Recent(r) | Row::Place(_, r) => r.y -= by,
        }
    }
}

pub fn hit(rows: &[Row], x: f64, y: f64) -> Option<Target> {
    rows.iter().find_map(|row| match row {
        Row::Place(i, r) if r.contains(x, y) => Some(Target::Place(*i)),
        Row::Recent(r) if r.contains(x, y) => Some(Target::Recent),
        _ => None,
    })
}

/// What the sidebar shows besides its rows.
pub struct Look<'a> {
    pub places: &'a [Place],
    pub app: Option<&'a App>,
    /// The place whose folder is open.
    pub current: Option<usize>,
    /// mark!("Recently used") is shown.
    pub recent: bool,
    pub hover: Target,
    pub pressed: Target,
}

/// The column behind the rows.
pub fn ground(out: &mut PixmapMut, style: &Style, area: Rect) {
    let p = style.palette;
    if let Some(tint) = rounded_left(area) {
        fill(out, &tint, FileDialog::sidebar(p));
    }
    // The hairline between sidebar and content.
    if let Some(line) = rounded(area.right() - 1.0, 0.0, 1.0, area.h, 0.0) {
        fill(out, &line, FileDialog::selected(p));
    }
}

pub fn draw(out: &mut PixmapMut, style: &Style, rows: &[Row], look: &Look<'_>) {
    let p = style.palette;
    for row in rows {
        match *row {
            Row::App(r) => draw_app(out, style, r, look.app),
            Row::Caps(label, r) => text(out, label, D.caps_size, r.x, r.y, p.text_dim),
            Row::Recent(r) => {
                let t = Target::Recent;
                let on = look.recent;
                let back = paint::state_fill(p, on, look.hover == t, look.pressed == t);
                draw_row(out, style, r, back, Symbol::History, tr(RECENT), "");
            }
            Row::Place(i, r) => {
                let Some(place) = look.places.get(i) else {
                    continue;
                };
                let target = Target::Place(i);
                let back = paint::state_fill(
                    p,
                    look.current == Some(i),
                    look.hover == target,
                    look.pressed == target,
                );
                let icon = place.kind.symbol();
                draw_row(out, style, r, back, icon, &place.label, &place.note);
            }
        }
    }
}

/// One row: its fill, symbol, label and a note at the right.
fn draw_row(
    out: &mut PixmapMut,
    style: &Style,
    r: Rect,
    back: Option<niwoe_tokens::Color>,
    icon: Symbol,
    label: &str,
    note: &str,
) {
    let p = style.palette;
    if let (Some(color), Some(shape)) = (back, rounded(r.x, r.y, r.w, r.h, D.nav_radius as f32)) {
        fill(out, &shape, color);
    }
    let x = r.x + D.nav_pad as f32;
    symbol(out, icon, p.text, D.nav_icon, x, r.middle());
    let label_x = x + D.nav_icon as f32 + D.button_gap as f32;
    let note_w = if note.is_empty() {
        0.0
    } else {
        niwoe_ui::measure_text(note, D.caption_size).0 as f32
    };
    let room = r.right() - D.nav_pad as f32 - label_x - note_w;
    let size = D.body_size;
    let top = r.y + (r.h - line_height(size)) / 2.0;
    paint::text_fit(out, label, size, label_x, top, room, p.text);
    if note_w > 0.0 {
        let top = r.y + (r.h - line_height(D.caption_size)) / 2.0;
        let nx = r.right() - D.nav_pad as f32 - note_w;
        text(out, note, D.caption_size, nx, top, p.text_dim);
    }
}

fn draw_app(out: &mut PixmapMut, style: &Style, r: Rect, app: Option<&App>) {
    let Some(app) = app else { return };
    let p = style.palette;
    let side = D.app_mark as f32;
    let x = r.x + D.sidebar_pad_x as f32 / 2.0;
    paint::mark(
        out,
        style,
        app.icon.as_deref(),
        &app.name,
        Rect::new(x, r.y, side, side),
    );
    let tx = x + side + D.button_gap as f32;
    let room = r.right() - tx;
    let top = r.middle() - line_height(D.body_size);
    paint::text_fit(out, &app.name, D.body_size, tx, top, room, p.text);
    text(
        out,
        t!("is waiting for a choice"),
        D.caption_size,
        tx,
        r.middle(),
        p.text_dim,
    );
}

/// The sidebar's tint: rounded at the window's left corners only.
fn rounded_left(area: Rect) -> Option<tiny_skia::Path> {
    let r = niwoe_tokens::corners::radius_f(D.corner_radius as f32);
    // Its straight edge on a whole pixel, as `rounded` does it.
    let factor = niwoe_ui::scale::current().factor();
    let edge = (area.right() * factor).round() / factor;
    let mut pb = tiny_skia::PathBuilder::new();
    let k = 0.552_284_8 * r;
    let (x0, y0, x1, y1) = (area.x, area.y, edge, area.bottom());
    pb.move_to(x0 + r, y0);
    pb.line_to(x1, y0);
    pb.line_to(x1, y1);
    pb.line_to(x0 + r, y1);
    pb.cubic_to(x0 + r - k, y1, x0, y1 - r + k, x0, y1 - r);
    pb.line_to(x0, y0 + r);
    pb.cubic_to(x0, y0 + r - k, x0 + r - k, y0, x0 + r, y0);
    pb.close();
    pb.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::theme::Theme;
    use std::path::PathBuf;

    fn place(kind: Kind) -> Place {
        Place {
            kind,
            label: "x".into(),
            path: PathBuf::from("/x"),
            note: String::new(),
        }
    }

    #[test]
    fn in_a_low_window_every_row_can_be_scrolled_to() {
        let inner = Rect::new(14.0, 20.0, 196.0, 200.0);
        let places = vec![place(Kind::Home); 12];
        let mut all = rows(inner, true, false, &places);
        let most = most(&all, inner);
        assert!(most > 0.0);
        shift(&mut all, most);
        assert_eq!(all.last().unwrap().rect().bottom(), inner.bottom());
        assert_eq!(
            super::most(&rows(inner, false, false, &places[..2]), inner),
            0.0
        );
    }

    #[test]
    fn groups_get_a_heading_only_when_they_have_places() {
        let inner = Rect::new(14.0, 20.0, 196.0, 700.0);
        let places = [
            place(Kind::Home),
            place(Kind::Own(Theme::Documents)),
            place(Kind::Device),
            place(Kind::Share),
        ];
        let rows = rows(inner, true, true, &places);
        let caps: Vec<&str> = rows
            .iter()
            .filter_map(|r| match r {
                Row::Caps(label, _) => Some(*label),
                _ => None,
            })
            .collect();
        assert_eq!(caps, ["ORTE", "GERÄTE", "NETZ"]);
        assert!(matches!(rows[0], Row::App(_)));
        let Row::Place(_, first) = rows[2] else {
            panic!()
        };
        assert_eq!(
            hit(&rows, (first.x + 5.0) as f64, (first.y + 5.0) as f64),
            Some(Target::Place(0))
        );
        // "Zuletzt verwendet" follows the home folder.
        let Row::Recent(recent) = rows[3] else {
            panic!()
        };
        assert_eq!(
            hit(&rows, (recent.x + 5.0) as f64, (recent.y + 5.0) as f64),
            Some(Target::Recent)
        );
    }
}
