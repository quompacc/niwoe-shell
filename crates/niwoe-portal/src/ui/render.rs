//! Drawing one dialog window into its shared-memory buffer (draft "NIWOE
//! Dateidialog", boards 01 and 02): the glass, the sidebar, the title
//! with the close button, the toolbar, the card with the files (see
//! `render_files.rs`), the key hints and the footer. Pure, no Wayland.

use niwoe_scene::draw::{fill, line_height, rounded, stroke, symbol, with_alpha};
use niwoe_scene::Style;
use niwoe_tokens::{Controls, FileDialog};
use niwoe_ui::effect::Symbol;
use tiny_skia::{Pixmap, PixmapMut, PixmapPaint, Transform};

use super::content::Mode;
use super::dialog::{Dialog, CANCEL, HIDDEN};
use super::icons::Icons;
use super::layout::{Rect, Target};
use super::paint::{self, round_fill, state_fill, text_fit, text_in};
use super::render_files::{self, Names};
use super::render_preview;
use super::render_save;
use super::render_search;
use super::sidebar::{self, Look};

const D: FileDialog = FileDialog::DEFAULT;

/// Hints under the list and under the grid (draft boards 01 and 02).
const LIST_HINTS: [(&[&str], &str); 4] = [
    (&["Leertaste"], "Vorschau"),
    (&["Strg", "L"], "Ort eintippen"),
    (&["Strg", "H"], "Versteckte"),
    (&["Esc"], "Abbrechen"),
];
const MANY_HINT: (&[&str], &str) = (&["Strg", "Klick"], "Mehrere wählen");
const GRID_HINTS: [(&[&str], &str); 5] = [
    (&["Leertaste"], "Vorschau"),
    (&["Pfeile"], "Bewegen"),
    (&["Enter"], "Öffnen"),
    (&["Strg", "1"], "Liste"),
    (&["Strg", "2"], "Raster"),
];

/// What a frame needs besides the dialog.
pub struct Frame<'a> {
    pub style: &'a Style,
    pub icons: &'a Icons,
    /// Cover of the glass (0..=255).
    pub cover: u8,
}

/// Render into `pixels` (`width`×`height`, BGRA premultiplied as
/// `wl_shm` ARGB8888 wants it). `scratch` holds the scrolled files.
pub fn render(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    dialog: &Dialog,
    frame: &Frame<'_>,
    scratch: &mut Option<Pixmap>,
    names: &mut Names,
) {
    let n = (width as usize) * (height as usize) * 4;
    let Some(buf) = pixels.get_mut(..n) else {
        return;
    };
    buf.fill(0);
    let Some(mut out) = PixmapMut::from_bytes(buf, width, height) else {
        return;
    };
    let out = &mut out;
    let style = frame.style;
    let p = style.palette;
    let l = &dialog.layout;

    if let Some(glass) = rounded(0.0, 0.0, l.width, l.height, D.corner_radius as f32) {
        fill(out, &glass, with_alpha(p.surface, frame.cover));
    }
    if let Some(word) = dialog.placeholder {
        placeholder(out, dialog, style, word);
        swap_channels(&mut pixels[..n]);
        return;
    }
    let look = Look {
        places: &dialog.places,
        app: dialog.app.as_ref(),
        current: dialog.current_place(),
        recent: dialog.browser.view == crate::files::browser::View::Recent,
        hover: dialog.hover,
        pressed: dialog.pressed,
    };
    sidebar::draw(out, style, l.sidebar, &dialog.side, &look);

    // Title and close button.
    let title_x = l.title.x + D.view_pad as f32;
    let title_top = l.title.y + (l.title.h - line_height(D.title_size)) / 2.0;
    text_fit(
        out,
        &dialog.title,
        D.title_size,
        title_x,
        title_top,
        l.close.x - title_x,
        p.text,
    );
    round_button(
        out,
        dialog,
        l.close,
        Target::Close,
        Symbol::Close,
        D.close_icon_size,
        true,
        style,
    );

    toolbar(out, dialog, style);
    render_save::name_row(out, dialog, style);
    render_save::new_folder_button(out, dialog, style);
    render_search::field(out, dialog, style);

    // The files and the facts.
    round_fill(out, l.card, D.card_radius as f32, FileDialog::fill(p));
    if l.facts.w > 0.0 {
        round_fill(out, l.facts, D.card_radius as f32, FileDialog::fill(p));
        if dialog.texts.target.is_some() {
            render_save::target(out, dialog, style);
        } else {
            render_files::facts(out, dialog, frame);
        }
    }
    render_files::head_and_note(out, dialog, style);
    render_search::scope(out, dialog, style);
    render_save::fix(out, dialog, style);
    render_save::hold(out, dialog, style);
    render_save::new_folder_row(out, dialog, style);
    let vp = dialog.content.viewport;
    let (vw, vh) = (vp.w.round() as u32, vp.h.round() as u32);
    if vw > 0 && vh > 0 && dialog.hold.is_none() {
        if scratch
            .as_ref()
            .is_none_or(|s| (s.width(), s.height()) != (vw, vh))
        {
            *scratch = Pixmap::new(vw, vh);
        }
        if let Some(canvas) = scratch.as_mut() {
            canvas.fill(tiny_skia::Color::TRANSPARENT);
            render_files::items(&mut canvas.as_mut(), dialog, frame, names);
            out.draw_pixmap(
                vp.x.round() as i32,
                vp.y.round() as i32,
                canvas.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
        }
        render_files::scrollbar(out, dialog, style);
    }

    // Key hints.
    match dialog.mode {
        _ if render_save::hints(out, p, dialog) => {}
        _ if render_search::hints(out, p, dialog) => {}
        Mode::List if dialog.browser.multiple => {
            let hints = [
                LIST_HINTS[0],
                MANY_HINT,
                LIST_HINTS[1],
                LIST_HINTS[2],
                LIST_HINTS[3],
            ];
            paint::hints(out, p, l.hints, &hints);
        }
        Mode::List => paint::hints(out, p, l.hints, &LIST_HINTS),
        Mode::Grid => paint::hints(out, p, l.hints, &GRID_HINTS),
    }

    footer(out, dialog, style);
    if dialog.menu.is_some() {
        menu(out, dialog, style);
    }
    render_search::context(out, dialog, style);
    render_preview::quick(out, dialog, frame);
    render_save::confirm(out, dialog, style);

    swap_channels(&mut pixels[..n]);
}

/// tiny-skia draws RGBA; the buffer is BGRA.
fn swap_channels(pixels: &mut [u8]) {
    for px in pixels.as_chunks_mut::<4>().0.iter_mut() {
        px.swap(0, 2);
    }
}

/// A round button: hover and press fill it, `quiet` ones have no fill at
/// rest.
#[allow(clippy::too_many_arguments)]
fn round_button(
    out: &mut PixmapMut,
    dialog: &Dialog,
    r: Rect,
    target: Target,
    icon: Symbol,
    size: u32,
    quiet: bool,
    style: &Style,
) {
    let p = style.palette;
    let enabled = match target {
        Target::Back => dialog.browser.can_go_back(),
        Target::Forward => dialog.browser.can_go_forward(),
        _ => true,
    };
    let hover = enabled && dialog.hover == target;
    let pressed = enabled && dialog.pressed == target;
    let back = state_fill(p, false, hover, pressed).or((!quiet).then(|| FileDialog::fill(p)));
    if let Some(color) = back {
        round_fill(out, r, r.w / 2.0, color);
    }
    let ink = if !enabled {
        with_alpha(p.text_dim, p.text_dim.a / 2)
    } else if hover {
        p.text
    } else {
        p.text_dim
    };
    symbol(
        out,
        icon,
        ink,
        size,
        r.x + (r.w - size as f32) / 2.0,
        r.middle(),
    );
}

fn toolbar(out: &mut PixmapMut, dialog: &Dialog, style: &Style) {
    let p = style.palette;
    let l = &dialog.layout;
    let icon = D.nav_icon;
    round_button(
        out,
        dialog,
        l.back,
        Target::Back,
        Symbol::ChevronLeft,
        icon,
        false,
        style,
    );
    round_button(
        out,
        dialog,
        l.forward,
        Target::Forward,
        Symbol::ChevronRight,
        icon,
        false,
        style,
    );

    // The path bar: crumbs, or the place being typed.
    let bar = l.path;
    round_fill(out, bar, bar.h / 2.0, FileDialog::fill(p));
    if let Some(typed) = &dialog.location {
        paint::focus_ring(out, p, bar, bar.h / 2.0);
        let pad = D.crumb_pad as f32 + D.row_pad as f32;
        let room = bar.w - 2.0 * pad;
        let mut shown = typed.as_str();
        while !shown.is_empty() && niwoe_ui::measure_text(shown, D.body_size).0 as f32 > room {
            let cut = shown.char_indices().nth(1).map_or(shown.len(), |(i, _)| i);
            shown = &shown[cut..];
        }
        let shown_w = niwoe_ui::measure_text(shown, D.body_size).0 as f32;
        let h = line_height(D.body_size);
        if dialog.location_all && !shown.is_empty() {
            let mark = Rect::new(bar.x + pad - 2.0, bar.middle() - h / 2.0, shown_w + 4.0, h);
            round_fill(out, mark, D.row_gap as f32, FileDialog::selected(p));
        }
        text_in(out, shown, D.body_size, bar, pad, p.text);
        let caret_x = bar.x + pad + shown_w + 1.0;
        if let Some(caret) = rounded(caret_x, bar.middle() - h / 2.0, 1.5, h, 0.0) {
            fill(out, &caret, p.text);
        }
    } else {
        let last = dialog.crumbs.len().saturating_sub(1);
        for (i, c) in dialog.crumbs.iter().enumerate() {
            let target = Target::Crumb(i);
            let back = state_fill(
                p,
                i == last,
                dialog.hover == target,
                dialog.pressed == target,
            );
            if let Some(color) = back {
                round_fill(out, c.rect, c.rect.h / 2.0, color);
            }
            let ink = if i == last { p.text } else { p.text_dim };
            let room = c.rect.w - 2.0 * D.crumb_pad as f32;
            let top = c.rect.y + (c.rect.h - line_height(D.body_size)) / 2.0;
            text_fit(
                out,
                &c.label,
                D.body_size,
                c.rect.x + D.crumb_pad as f32,
                top,
                room,
                ink,
            );
            if i < last {
                let x = c.rect.right() + D.nav_gap as f32;
                symbol(
                    out,
                    Symbol::ChevronRight,
                    p.text_dim,
                    D.crumb_icon,
                    x,
                    bar.middle(),
                );
            }
        }
    }

    // List or grid.
    let sp = D.switch_pad as f32;
    let seg = Rect::new(
        l.list.x - sp,
        l.list.y - sp,
        l.grid.right() - l.list.x + 2.0 * sp,
        l.list.h + 2.0 * sp,
    );
    round_fill(out, seg, seg.h / 2.0, FileDialog::fill(p));
    for (r, target, icon, mode) in [
        (l.list, Target::List, Symbol::List, Mode::List),
        (l.grid, Target::Grid, Symbol::Grid, Mode::Grid),
    ] {
        let on = dialog.mode == mode;
        if let Some(color) = state_fill(p, on, dialog.hover == target, dialog.pressed == target) {
            round_fill(out, r, r.h / 2.0, color);
        }
        let ink = if on { p.text } else { p.text_dim };
        let size = D.nav_icon;
        symbol(
            out,
            icon,
            ink,
            size,
            r.x + (r.w - size as f32) / 2.0,
            r.middle(),
        );
    }
}

fn footer(out: &mut PixmapMut, dialog: &Dialog, style: &Style) {
    let p = style.palette;
    let f = &dialog.footer;
    let line = dialog.layout.footer;
    if let Some(hair) = rounded(line.x, line.y, line.w, 1.0, 0.0) {
        fill(out, &hair, FileDialog::selected(p));
    }
    if f.filter.w > 0.0 {
        let r = f.filter;
        let back = state_fill(
            p,
            dialog.menu.is_some(),
            dialog.hover == Target::Filter,
            dialog.pressed == Target::Filter,
        )
        .unwrap_or(FileDialog::fill(p));
        round_fill(out, r, r.h / 2.0, back);
        let pad = D.button_pad as f32;
        let icon = D.crumb_icon;
        symbol(
            out,
            Symbol::Document,
            p.text,
            icon + 2,
            r.x + pad,
            r.middle(),
        );
        let tx = r.x + pad + (icon + 2) as f32 + D.card_pad as f32;
        let room = r.right() - pad - icon as f32 - D.card_pad as f32 - tx;
        let top = r.y + (r.h - line_height(D.body_size)) / 2.0;
        text_fit(
            out,
            &dialog.texts.filter,
            D.body_size,
            tx,
            top,
            room,
            p.text,
        );
        symbol(
            out,
            Symbol::ChevronDown,
            p.text_dim,
            icon,
            r.right() - pad - icon as f32,
            r.middle(),
        );
    }
    let t = f.toggle;
    paint::switch(out, p, t.x, t.middle(), dialog.browser.show_hidden);
    let label_x = D.toggle_width as f32 + D.card_pad as f32 * 1.5;
    text_in(out, HIDDEN, D.small_size, t, label_x, p.text);
    let hover = |target| dialog.hover == target;
    let pressed = |target| dialog.pressed == target;
    paint::pill(
        out,
        p,
        f.cancel,
        CANCEL,
        false,
        true,
        hover(Target::Cancel),
        pressed(Target::Cancel),
    );
    let on = dialog.texts.accept_on;
    paint::pill(
        out,
        p,
        f.accept,
        &dialog.texts.accept,
        true,
        on,
        hover(Target::Accept),
        pressed(Target::Accept),
    );
}

/// The menu of filters above the filter pill.
fn menu(out: &mut PixmapMut, dialog: &Dialog, style: &Style) {
    let p = style.palette;
    let Some(rows) = &dialog.menu else { return };
    let (Some(first), Some(last)) = (rows.first(), rows.last()) else {
        return;
    };
    let pad = D.card_pad as f32;
    let card = Rect::new(
        first.x - pad,
        first.y - pad,
        first.w + 2.0 * pad,
        last.bottom() - first.y + 2.0 * pad,
    );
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
    for (i, (r, filter)) in rows.iter().zip(dialog.browser.filters.iter()).enumerate() {
        let target = Target::Menu(i);
        if let Some(color) = state_fill(p, false, dialog.hover == target, dialog.pressed == target)
        {
            round_fill(out, *r, D.nav_radius as f32, color);
        }
        let x = r.x + D.nav_pad as f32;
        if dialog.browser.filter == Some(i) {
            symbol(
                out,
                Symbol::Check,
                p.accent,
                Controls::SYMBOL_SIZE,
                x,
                r.middle(),
            );
        }
        let tx = x + Controls::SYMBOL_SIZE as f32 + D.card_pad as f32;
        let top = r.y + (r.h - line_height(D.body_size)) / 2.0;
        text_fit(
            out,
            &filter.name,
            D.body_size,
            tx,
            top,
            r.right() - D.nav_pad as f32 - tx,
            p.text,
        );
    }
}

/// Saving and "Öffnen mit" for now: the title, a word, "Abbrechen".
fn placeholder(out: &mut PixmapMut, dialog: &Dialog, style: &Style, word: &str) {
    let p = style.palette;
    let l = &dialog.layout;
    let x = D.view_pad as f32;
    let top = (l.title.h - line_height(D.title_size)) / 2.0;
    text_fit(
        out,
        &dialog.title,
        D.title_size,
        x,
        top,
        l.close.x - x,
        p.text,
    );
    round_button(
        out,
        dialog,
        l.close,
        Target::Close,
        Symbol::Close,
        D.close_icon_size,
        true,
        style,
    );
    let mid = l.height / 2.0 - line_height(D.title_size) / 2.0;
    niwoe_scene::draw::text_centered(out, word, D.title_size, l.width / 2.0, mid, p.text_dim);
    let f = &dialog.footer;
    let hover = dialog.hover == Target::Cancel;
    paint::pill(
        out,
        p,
        f.cancel,
        CANCEL,
        false,
        true,
        hover,
        dialog.pressed == Target::Cancel,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::portal::Options;

    #[test]
    fn a_frame_covers_the_window_with_glass() {
        let theme = niwoe_config::ThemeConfig::default();
        let style = Style::from_theme(&theme);
        let (w, h) = (900u32, 600u32);
        let mut dialog = Dialog::new("Datei öffnen".into(), &Options::default(), "/".into());
        dialog.browser.start();
        dialog.resize(w as i32, h as i32);
        let icons = Icons::default();
        let frame = Frame {
            style: &style,
            icons: &icons,
            cover: 200,
        };
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        let (mut scratch, mut names) = (None, Names::default());
        render(&mut pixels, w, h, &dialog, &frame, &mut scratch, &mut names);
        let at = |x: u32, y: u32| pixels[((y * w + x) * 4 + 3) as usize];
        assert!(at(w / 2, h / 2) >= 200, "glass in the middle");
        assert_eq!(at(0, 0), 0, "rounded corner stays clear");
        assert!(scratch.is_some(), "the files have their own canvas");
    }
}
