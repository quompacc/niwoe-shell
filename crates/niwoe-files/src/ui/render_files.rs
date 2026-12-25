//! Drawing the files: tiles or rows, the note of an empty folder, the
//! scroll bar, and the facts of the file with the focus.

use std::sync::Arc;

use niwoe_folder::browser::Sort;
use niwoe_folder::held::key;
use niwoe_folder::picture::{self, folder};
use niwoe_folder::preview::Preview;
use niwoe_folder::Entry;
use niwoe_i18n::t;
use niwoe_scene::draw::{line_height, rounded, stroke, symbol, text, text_centered, with_alpha};
use niwoe_scene::kit::{clipped, focus_ring, round_fill, state_fill, text_fit, whole, Rect};
use niwoe_tokens::{Color, FileDialog, Hub, Palette};
use niwoe_ui::effect::Symbol;
use tiny_skia::{FillRule, FilterQuality, Paint, Path, Pattern, Pixmap, PixmapMut, SpreadMode};

use super::app::App;
use super::layout::{Columns, Target};
use super::render::{right, top_in, touched, Frame, M};

/// The sign and colour of a file without a picture.
fn sign(e: &Entry, p: Palette) -> (Symbol, Color) {
    if e.mime.starts_with("x-niwoe/") {
        return (Symbol::NetworkWired, p.accent);
    }
    if e.dir {
        return (Symbol::Folder, p.accent);
    }
    let mime = &*e.mime;
    let sign = match mime.split('/').next().unwrap_or_default() {
        "image" => Symbol::Image,
        "audio" => Symbol::Music,
        "video" => Symbol::Video,
        "text" => Symbol::TextLines,
        _ if is_archive(mime) => Symbol::Archive,
        _ => Symbol::Document,
    };
    (sign, p.text_dim)
}

pub fn is_archive(mime: &str) -> bool {
    [
        "zip",
        "tar",
        "7z-compressed",
        "rar",
        "gzip",
        "xz",
        "bzip",
        "zstd",
        "compressed",
        "iso9660",
        "cd-image",
        "archive",
    ]
    .iter()
    .any(|part| mime.contains(part))
        && !mime.contains("opendocument")
        && !mime.contains("openxmlformats")
        && !mime.contains("epub")
}

pub fn files(out: &mut PixmapMut, app: &App, f: &mut Frame) {
    let p = f.style.palette;
    if let Some((title, below)) = &app.note {
        return note(out, app, p, title, below);
    }
    if app.settings.list {
        heads(out, app, p);
    }
    let area = app.layout.files;
    clipped(out, &mut f.scratch.files, area, |out| {
        for vis in app.grid.visible(app.scroll) {
            let Some(e) = app.browser.entry(vis) else {
                continue;
            };
            let mut r = app.grid.rect(vis, app.scroll);
            r.x -= area.x;
            r.y -= area.y;
            let (hover, pressed) = touched(app, Target::Item(vis));
            if let Some(color) = state_fill(p, e.chosen, hover, pressed) {
                round_fill(out, r, M.radius as f32, color);
            }
            // The ring tells the focus apart where the choice does not.
            if app.browser.focus == Some(vis) && !e.chosen {
                focus_ring(out, p, r, M.radius as f32);
            }
            if app.settings.list {
                row(out, app, p, e, r);
            } else {
                tile(out, app, p, e, r);
            }
        }
        if let Some((a, b)) = app.band.filter(|(a, b)| a != b) {
            let r = Rect::new(
                a.0.min(b.0) - area.x,
                a.1.min(b.1) - area.y - app.scroll,
                (a.0 - b.0).abs(),
                (a.1 - b.1).abs(),
            );
            round_fill(out, r, 0.0, with_alpha(p.accent, Hub::DEFAULT.accent_alpha));
            if let Some(edge) = rounded(r.x + 0.5, r.y + 0.5, r.w - 1.0, r.h - 1.0, 0.0) {
                stroke(out, &edge, p.accent, 1.0);
            }
        }
    });
    if let Some(handle) = app.layout.handle(app.scroll, app.grid.most()) {
        let on = app.hover == Target::Scrollbar || app.grip.is_some();
        let color = if on {
            p.text_dim
        } else {
            FileDialog::selected(p)
        };
        round_fill(out, handle, handle.w / 2.0, color);
    }
}

fn note(out: &mut PixmapMut, app: &App, p: Palette, title: &str, below: &str) {
    let r = app.layout.files;
    let (cx, middle) = (r.x + r.w / 2.0, r.middle() - M.head as f32 / 2.0);
    let size = M.note_symbol;
    let x = cx - size as f32 / 2.0;
    let sign = match app.browser.error {
        Some(niwoe_folder::Failure::Denied) => Symbol::Lock,
        Some(_) => Symbol::Warning,
        None => Symbol::Folder,
    };
    symbol(out, sign, p.text_dim, size, x, middle - size as f32);
    text_centered(out, title, M.text, cx, middle, p.text);
    let next = middle + line_height(M.text) + M.menu_pad as f32;
    text_centered(out, below, M.small, cx, next, p.text_dim);
}

fn heads(out: &mut PixmapMut, app: &App, p: Palette) {
    let r = app.layout.heads;
    let c = Columns::new(r.w);
    let b = &app.browser;
    let top = top_in(r, M.small);
    let mut head = |label: &str, sort: Sort, x: f32, right: bool| {
        let active = b.sort == sort;
        let arrow = M.place_pad as f32;
        let w = niwoe_ui::measure_text(label, M.small).0 as f32;
        let x = if right { x - w } else { x };
        let ink = if app.hover == Target::Head(sort) || active {
            p.text
        } else {
            p.text_dim
        };
        text(out, label, M.small, r.x + x, top, ink);
        if active {
            let sign = if b.descending {
                Symbol::ChevronDown
            } else {
                Symbol::ChevronUp
            };
            let size = FileDialog::DEFAULT.crumb_icon - 2;
            let at = if right {
                x - size as f32 - 2.0
            } else {
                x + w + arrow / 2.0
            };
            symbol(out, sign, ink, size, r.x + at, r.middle());
        }
    };
    head(t!("Name"), Sort::Name, c.name, false);
    if let Some(date) = c.date {
        head(t!("Changed"), Sort::Modified, date, false);
    }
    head(t!("Size"), Sort::Size, c.size, true);
}

fn ink_of(app: &App, e: &Entry, p: Palette) -> Color {
    if e.hidden || app.is_cut(e) {
        p.text_dim
    } else {
        p.text
    }
}

fn row(out: &mut PixmapMut, app: &App, p: Palette, e: &Entry, r: Rect) {
    let c = Columns::new(app.layout.heads.w);
    let left = r.x + M.place_pad as f32;
    if is_folder(e) {
        let high = M.row_folder as f32;
        let x = left + (M.row_sign as f32 - picture::width(high)) / 2.0;
        folder(out, p, e.theme, high, x, r.middle());
    } else {
        let (sign, color) = sign(e, p);
        let x = left + (M.row_sign - M.icon as i32) as f32 / 2.0;
        symbol(out, sign, color, M.icon, x, r.middle());
    }
    let (x, top) = (r.x + c.name, top_in(r, M.text));
    text_fit(out, &e.name, M.text, x, top, c.name_w, ink_of(app, e, p));
    if !e.place.is_empty() {
        // A hit of the search: where it lies, after its name.
        let used = niwoe_ui::measure_text(&e.name, M.text).0 as f32 + M.pad as f32;
        if used < c.name_w {
            let top = top_in(r, M.small);
            text_fit(
                out,
                &e.place,
                M.small,
                x + used,
                top,
                c.name_w - used,
                p.text_dim,
            );
        }
    }
    if let Some(date) = c.date {
        let top = top_in(r, M.small);
        text(out, &e.date, M.small, r.x + date, top, p.text_dim);
    }
    right(out, &e.amount, r.x + c.size, r, p.text_dim);
}

fn tile(out: &mut PixmapMut, app: &App, p: Palette, e: &Entry, r: Rect) {
    let pad = M.tile_pad as f32;
    let w = r.w - 2.0 * pad;
    let frame = Rect::new(r.x + pad, r.y + pad, w, (w * M.tile_shape).round());
    let px = app.tile_px(niwoe_ui::scale::current());
    let picture = app.previews.image(key(&app.browser.dir, e), px);
    match picture {
        Some(image) => cover(out, p, image, frame),
        None if is_folder(e) => large(out, p, e, frame),
        None => {
            round_fill(out, frame, M.radius as f32, FileDialog::fill(p));
            let (sign, color) = sign(e, p);
            let size = M.tile_symbol;
            let x = frame.x + (frame.w - size as f32) / 2.0;
            symbol(out, sign, color, size, x, frame.middle());
        }
    }
    let top = frame.bottom() + pad;
    text_fit(out, &e.name, M.text, frame.x, top, w, ink_of(app, e, p));
    let below = if e.place.is_empty() {
        &e.amount
    } else {
        &e.place
    };
    let top = top + line_height(M.text);
    text_fit(out, below, M.small, frame.x, top, w, p.text_dim);
}

/// A folder of the disk, not a computer or share in the network.
fn is_folder(e: &Entry) -> bool {
    e.dir && !e.mime.starts_with("x-niwoe/")
}

/// A folder in place of a picture.
fn large(out: &mut PixmapMut, p: Palette, e: &Entry, r: Rect) {
    let high = (r.h * M.tile_folder).round();
    let x = r.x + (r.w - picture::width(high)) / 2.0;
    folder(out, p, e.theme, high, x, r.middle());
}

/// A picture filling `r`, its middle kept. Small ones and those of a very
/// different shape are shown whole.
fn cover(out: &mut PixmapMut, p: Palette, image: &Arc<Pixmap>, r: Rect) {
    let Some(path) = rounded(r.x, r.y, r.w, r.h, M.radius as f32) else {
        return;
    };
    let factor = niwoe_ui::scale::current().factor();
    let (w, h) = (image.width() as f32, image.height() as f32);
    let small = w < r.w * factor * 0.8 && h < r.h * factor * 0.8;
    if small || w > 2.0 * h || h > 2.0 * w {
        round_fill(out, r, M.radius as f32, FileDialog::fill(p));
        niwoe_scene::kit::image(out, image, r);
        return;
    }
    let Some(at) = niwoe_ui::effect::image_cover_transform(image, whole(r), 0.5) else {
        return;
    };
    pattern(out, &path, image, at);
}

fn pattern(out: &mut PixmapMut, path: &Path, image: &Pixmap, at: tiny_skia::Transform) {
    let paint = Paint {
        shader: Pattern::new(
            image.as_ref(),
            SpreadMode::Pad,
            FilterQuality::Bilinear,
            1.0,
            at,
        ),
        anti_alias: true,
        ..Paint::default()
    };
    let scale = niwoe_ui::scale::transform();
    out.fill_path(path, &paint, FillRule::Winding, scale, None);
}

pub fn details(out: &mut PixmapMut, app: &App, p: Palette) {
    let area = app.layout.details;
    round_fill(out, area, M.radius as f32, FileDialog::fill(p));
    let pad = M.tile_pad as f32 * 2.0;
    let (x, w) = (area.x + pad, area.w - 2.0 * pad);
    let frame = Rect::new(x, area.y + pad, w, M.details_picture as f32);
    let one = app
        .browser
        .focused()
        .filter(|_| app.browser.chosen_sum().0 <= 1);
    let px = app.details_px(niwoe_ui::scale::current());
    let preview = one.and_then(|e| app.previews.get(key(&app.browser.dir, e), px));
    match preview {
        Some(Preview::Image { image, .. }) => niwoe_scene::kit::image(out, image, frame),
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
