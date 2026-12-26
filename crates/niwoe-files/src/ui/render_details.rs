//! The small preview beside the files: a click on a file shows it there.

use niwoe_folder::held::key;
use niwoe_folder::outside::is_page;
use niwoe_folder::picture::{self, folder};
use niwoe_folder::preview::Preview;
use niwoe_scene::draw::{line_height, symbol, text};
use niwoe_scene::kit::{rim, round_fill, text_fit, Rect};
use niwoe_tokens::{FileDialog, Palette};
use niwoe_ui::effect::Symbol;
use tiny_skia::{Pixmap, PixmapMut};

use super::app::App;
use super::render::{top_in, M};
use super::render_files::{is_folder, sign};

/// The picture is as high as it needs, but leaves room for the facts.
fn high(preview: Option<&Preview>, w: f32, room: f32) -> f32 {
    let least = M.details_least as f32;
    let most = (room - M.details_facts as f32).min(M.details_picture as f32);
    let wants = match preview {
        Some(Preview::Image { image, .. }) => {
            let factor = niwoe_ui::scale::current().factor();
            let (iw, ih) = (image.width() as f32, image.height() as f32);
            (ih / factor * (w * factor / iw).min(1.0)).round()
        }
        Some(Preview::Text { .. }) => M.details_picture as f32,
        _ => least,
    };
    wants.min(most.max(least)).max(least)
}

/// A picture in the middle of `r`, whole. A page has an edge: white paper
/// on light ground has none of its own.
fn whole_picture(out: &mut PixmapMut, p: Palette, image: &Pixmap, r: Rect, page: bool) {
    let factor = niwoe_ui::scale::current().factor();
    let (w, h) = (
        image.width() as f32 / factor,
        image.height() as f32 / factor,
    );
    let by = (r.w / w).min(r.h / h).min(1.0);
    let (w, h) = ((w * by).round(), (h * by).round());
    let area = Rect::new(
        (r.x + (r.w - w) / 2.0).round(),
        (r.y + (r.h - h) / 2.0).round(),
        w,
        h,
    );
    niwoe_scene::kit::image(out, image, area);
    if page {
        rim(out, area, 0.0, p.border);
    }
}

/// The file with the focus: what it looks like, and what is known of it.
pub fn details(out: &mut PixmapMut, app: &App, p: Palette) {
    let area = app.layout.details;
    round_fill(out, area, M.radius as f32, FileDialog::fill(p));
    let pad = M.tile_pad as f32 * 2.0;
    let (x, w) = (area.x + pad, area.w - 2.0 * pad);
    let one = app
        .browser
        .focused()
        .filter(|_| app.browser.chosen_sum().0 <= 1);
    let px = app.details_px(niwoe_ui::scale::current());
    let preview = one.and_then(|e| app.previews.get(key(&app.browser.dir, e), px));
    let frame = Rect::new(x, area.y + pad, w, high(preview, w, area.h));
    match preview {
        Some(Preview::Image { image, .. }) => {
            let page = one.is_some_and(|e| is_page(&e.mime));
            whole_picture(out, p, image, frame, page);
        }
        Some(Preview::Text { head, .. }) => {
            let line = line_height(M.small);
            let room = (frame.h / line) as usize;
            for (i, s) in head.iter().take(room).enumerate() {
                let y = frame.y + i as f32 * line;
                text_fit(out, s, M.small, frame.x, y, frame.w, p.text_dim);
            }
        }
        _ if one.is_some_and(is_folder) => {
            let high = frame.w * M.tile_shape * M.tile_folder;
            let high = high.min(frame.h);
            let x = frame.x + (frame.w - picture::width(high)) / 2.0;
            let theme = one.and_then(|e| e.theme);
            folder(out, p, theme, high, x, frame.middle());
        }
        _ => {
            let (sign, color) = one.map_or((Symbol::Folder, p.text_dim), |e| sign(e, p));
            let size = M.tile_symbol;
            let x = frame.x + (frame.w - size as f32) / 2.0;
            symbol(out, sign, color, size, x, frame.middle());
        }
    }
    let mut y = frame.bottom() + pad;
    text_fit(out, &app.title, M.text, x, y, w, p.text);
    y += line_height(M.text);
    text_fit(out, &app.kind, M.small, x, y, w, p.text_dim);
    y += line_height(M.small) + pad;
    for (label, value) in &app.facts {
        let r = Rect::new(x, y, w, M.list_head as f32);
        round_fill(out, Rect::new(x, y, w, 1.0), 0.0, FileDialog::selected(p));
        text(out, label, M.small, x, top_in(r, M.small), p.text_dim);
        let used = niwoe_ui::measure_text(label, M.small).0 as f32 + pad;
        let wide = niwoe_ui::measure_text(value, M.small).0 as f32;
        let start = x + (w - wide).max(used);
        text_fit(
            out,
            value,
            M.small,
            start,
            top_in(r, M.small),
            x + w - start,
            p.text,
        );
        y += r.h;
    }
}
