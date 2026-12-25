//! Drawing a page of Markdown.

use niwoe_scene::draw::{rounded, stroke, symbol};
use niwoe_scene::kit::{capsule_fill, round_fill, Rect};
use niwoe_tokens::{FileDialog, Palette, Preview};
use niwoe_ui::effect::Symbol;
use tiny_skia::{FilterQuality, PixmapMut, PixmapPaint, Transform};

use crate::app::{App, Picture, M};
use crate::page::{Page, Shape};

pub fn page(out: &mut PixmapMut, app: &mut App, p: Palette) {
    let (left, top) = (app.page_left(), M.top as f32 - app.page_scroll);
    let height = app.height;
    let App {
        page,
        faces,
        pictures,
        picked,
        search,
        ..
    } = app;
    let Some(page) = page else { return };
    let page: &Page = page;
    let seen = |r: &Rect| r.bottom() + top > 0.0 && r.y + top < height;
    let on = |r: &Rect| Rect::new(r.x + left, r.y + top, r.w, r.h);
    let radius = M.button_radius as f32;
    for shape in &page.shapes {
        match shape {
            Shape::Box(r) if seen(r) => round_fill(out, on(r), radius, FileDialog::fill(p)),
            Shape::Head(r) if seen(r) => round_fill(out, on(r), radius, FileDialog::fill(p)),
            Shape::Line(r) if seen(r) => round_fill(out, on(r), 0.0, FileDialog::selected(p)),
            Shape::Dot(r) if seen(r) => capsule_fill(out, on(r), p.accent),
            Shape::Check(r, done) if seen(r) => check(out, on(r), *done, p),
            Shape::Picture(r, i) if seen(r) => {
                if let Some(Picture::There(image, _, _)) = pictures.get(&page.pictures[*i]) {
                    picture(out, image, on(r));
                }
            }
            _ => {}
        }
    }
    let picked = picked.0.min(picked.1)..picked.0.max(picked.1);
    let found = search.as_ref().map_or(&[][..], |s| &s.shown[..]);
    let current = search.as_ref().map_or(0, |s| s.at);
    for row in &page.rows {
        let y = row.top + top;
        if y + row.height < 0.0 || y > height {
            continue;
        }
        for piece in &page.pieces[row.pieces.clone()] {
            let x = piece.x + left;
            let look = piece.look;
            if look.code {
                let area = Rect::new(x - 2.0, y + 2.0, piece.width + 4.0, row.height - 4.0);
                round_fill(out, area, 4.0, FileDialog::fill(p));
            }
            let mut mark = |out: &mut PixmapMut, range: std::ops::Range<usize>| {
                if range.start < piece.at.end && range.end > piece.at.start {
                    let (a, b) = page.span(faces, piece, range);
                    let area = Rect::new(x + a, y, b - a, row.height);
                    round_fill(out, area, 0.0, Preview::mark(p));
                }
            };
            let start = found.partition_point(|f| f.1 <= piece.at.start);
            let here = found[start..].iter().enumerate();
            for (i, f) in here.take_while(|(_, f)| f.0 < piece.at.end) {
                mark(out, f.0..f.1);
                if start + i == current {
                    mark(out, f.0..f.1);
                }
            }
            mark(out, picked.clone());
            let ink = match () {
                _ if look.link.is_some() => p.accent,
                _ if look.dim => p.text_dim,
                _ => p.text,
            };
            let baseline = row.baseline + top;
            let text = &page.plain[piece.at.clone()];
            faces.draw(out, piece.face, text, piece.size, x, baseline, ink);
            if look.struck {
                let line = Rect::new(x, (baseline - piece.size * 0.3).round(), piece.width, 1.0);
                round_fill(out, line, 0.0, ink);
            }
            if look.link.is_some() {
                let line = Rect::new(x, baseline.round() + 2.0, piece.width, 1.0);
                round_fill(out, line, 0.0, ink);
            }
        }
    }
}

fn check(out: &mut PixmapMut, r: Rect, done: bool, p: Palette) {
    if done {
        round_fill(out, r, 4.0, p.accent);
        let icon = (r.w * 0.75) as u32;
        let x = r.x + (r.w - icon as f32) / 2.0;
        symbol(out, Symbol::Check, p.on_accent(), icon, x, r.middle());
    } else if let Some(path) = rounded(r.x + 0.5, r.y + 0.5, r.w - 1.0, r.h - 1.0, 4.0) {
        stroke(out, &path, p.text_dim, 1.5);
    }
}

fn picture(out: &mut PixmapMut, image: &tiny_skia::Pixmap, r: Rect) {
    let f = niwoe_ui::scale::current().factor();
    let (w, h) = (image.width() as f32, image.height() as f32);
    let paint = PixmapPaint {
        quality: FilterQuality::Bilinear,
        ..PixmapPaint::default()
    };
    let at = Transform::from_row(r.w * f / w, 0.0, 0.0, r.h * f / h, r.x * f, r.y * f);
    out.draw_pixmap(0, 0, image.as_ref(), &paint, at, None);
}
