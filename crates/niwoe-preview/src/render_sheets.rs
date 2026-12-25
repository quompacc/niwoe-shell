//! Drawing the pages of a PDF.

use niwoe_scene::kit::{round_fill, text_in, Rect};
use niwoe_scene::Style;
use niwoe_tokens::{Palette, Preview};
use tiny_skia::{FilterQuality, Pixmap, PixmapMut, PixmapPaint, Transform};

use crate::app::{App, M};
use crate::bar::{self, label};
use crate::render::{raised, sign};

pub fn sheets(out: &mut PixmapMut, app: &App, p: Palette) {
    let Some(sheets) = &app.sheets else { return };
    let (from, to) = sheets.selection();
    for page in sheets.seen(app.height) {
        let area = sheets.area(page);
        round_fill(out, area, 0.0, Preview::PAPER);
        if let Some(image) = sheets.image(page) {
            picture(out, image, area);
        }
        let mut mark = |from, to| {
            for r in sheets.marks(page, from, to) {
                round_fill(out, r, 2.0, Preview::paper_mark(p));
            }
        };
        if let Some(search) = &app.search {
            let start = search.found.partition_point(|f| f.0.line < page);
            let here = search.found[start..].iter().enumerate();
            for (i, f) in here.take_while(|(_, f)| f.0.line == page) {
                mark(f.0, f.1);
                if start + i == search.at {
                    mark(f.0, f.1);
                }
            }
        }
        mark(from, to);
    }
}

/// Dot by dot when it fits, else stretched.
fn picture(out: &mut PixmapMut, image: &Pixmap, r: Rect) {
    let f = niwoe_ui::scale::current().factor();
    let (w, h) = (image.width() as f32, image.height() as f32);
    let (sx, sy) = (r.w * f / w, r.h * f / h);
    let whole = (r.w * f - w).abs() < 2.0 && (r.h * f - h).abs() < 2.0;
    let (sx, sy, quality) = match whole {
        true => (1.0, 1.0, FilterQuality::Nearest),
        false => (sx, sy, FilterQuality::Bilinear),
    };
    let paint = PixmapPaint {
        quality,
        ..PixmapPaint::default()
    };
    let at = Transform::from_row(sx, 0.0, 0.0, sy, (r.x * f).round(), (r.y * f).round());
    out.draw_pixmap(0, 0, image.as_ref(), &paint, at, None);
}

/// What can be done with the selection, beneath it.
pub fn offer(out: &mut PixmapMut, app: &App, style: &Style) {
    let Some(offer) = bar::offer(app) else { return };
    let p = style.palette;
    raised(out, offer.area, M.button_radius as f32 + 2.0, style);
    for (item, r) in &offer.items {
        let hover = app.hover == Some(*item);
        let pressed = hover && app.pressed == Some(*item);
        if let Some(color) = niwoe_scene::kit::state_fill(p, false, hover, pressed) {
            round_fill(out, *r, M.button_radius as f32, color);
        }
        let x = r.x + M.switch_side as f32;
        if let Some(sign) = sign(*item) {
            niwoe_scene::draw::symbol(out, sign, p.text, M.small_icon, x, r.middle());
        }
        let dx = (M.switch_side + M.small_icon as i32 + M.item_gap) as f32;
        text_in(out, label(*item), M.label, *r, dx, p.text);
    }
}
