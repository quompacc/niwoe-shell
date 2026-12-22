//! Small drawing pieces the dialog's parts share: fills for rest, hover,
//! pressed and chosen, text cut to its room, an item's mark, pills, the
//! focus ring, the check circle, the switch and key caps.

use std::sync::Arc;

use niwoe_scene::draw::{
    fill, line_height, rounded, stroke, symbol, text, text_centered, with_alpha,
};
use niwoe_scene::Style;
use niwoe_tokens::{Color, Controls, FileDialog, Hub, Interaction, Keycap, Palette};
use niwoe_ui::effect::Symbol;
use tiny_skia::{Pixmap, PixmapMut};

use super::layout::Rect;

const D: FileDialog = FileDialog::DEFAULT;

/// The fill of a row, place or crumb: chosen, under the pointer, pressed.
pub fn state_fill(p: Palette, chosen: bool, hover: bool, pressed: bool) -> Option<Color> {
    let base = if chosen {
        Some(FileDialog::selected(p))
    } else if hover || pressed {
        Some(FileDialog::fill(p))
    } else {
        None
    };
    match (base, pressed) {
        (Some(color), true) => Some(Color {
            a: color.a.saturating_add(Interaction::GLASS_PRESSED_ALPHA),
            ..color
        }),
        _ => base,
    }
}

/// A rounded fill, if the rectangle is not empty.
pub fn round_fill(out: &mut PixmapMut, r: Rect, radius: f32, color: Color) {
    if let Some(path) = rounded(r.x, r.y, r.w, r.h, radius) {
        fill(out, &path, color);
    }
}

/// `s` at `x`, its line box at `top`, cut with "…" to `room` pixels.
pub fn text_fit(
    out: &mut PixmapMut,
    s: &str,
    size: f32,
    x: f32,
    top: f32,
    room: f32,
    color: Color,
) {
    if room <= 0.0 {
        return;
    }
    if niwoe_ui::measure_text(s, size).0 as f32 <= room {
        text(out, s, size, x, top, color);
    } else {
        let cut = niwoe_ui::truncate_to_fit(s, room as i32, size);
        text(out, &cut, size, x, top, color);
    }
}

/// Text vertically centred in `r`, from its left edge plus `dx`.
pub fn text_in(out: &mut PixmapMut, s: &str, size: f32, r: Rect, dx: f32, color: Color) {
    text(
        out,
        s,
        size,
        r.x + dx,
        r.y + (r.h - line_height(size)) / 2.0,
        color,
    );
}

/// An app's or item's mark: its icon on the soft accent, else its
/// initial.
pub fn mark(out: &mut PixmapMut, style: &Style, icon: Option<&Pixmap>, name: &str, r: Rect) {
    let p = style.palette;
    let soft = Color {
        a: Hub::DEFAULT.accent_alpha,
        ..p.accent
    };
    round_fill(out, r, Hub::DEFAULT.icon_box_radius as f32, soft);
    match icon {
        Some(icon) => {
            let side = r.w * Hub::DEFAULT.app_icon_size as f32 / Hub::DEFAULT.icon_box_size as f32;
            image(
                out,
                icon,
                Rect::new(
                    r.x + (r.w - side) / 2.0,
                    r.y + (r.h - side) / 2.0,
                    side,
                    side,
                ),
            );
        }
        None => {
            let letter = name.chars().find(|c| c.is_alphanumeric()).unwrap_or('?');
            let mut buf = [0u8; 4];
            let upper = letter.to_uppercase().next().unwrap_or(letter);
            let s = upper.encode_utf8(&mut buf);
            let size = D.body_size + 1.0;
            text_centered(
                out,
                s,
                size,
                r.x + r.w / 2.0,
                r.y + (r.h - line_height(size)) / 2.0,
                p.accent,
            );
        }
    }
}

/// Draw into `area` through a canvas of its own (`scratch`, kept for the
/// next frame), so what runs over the edges is cut off.
pub fn clipped(
    out: &mut PixmapMut,
    scratch: &mut Option<Pixmap>,
    area: Rect,
    draw: impl FnOnce(&mut PixmapMut),
) {
    let r = niwoe_ui::scale::rect(whole(area));
    if r.width <= 0 || r.height <= 0 {
        return;
    }
    let size = (r.width as u32, r.height as u32);
    if scratch
        .as_ref()
        .is_none_or(|s| (s.width(), s.height()) != size)
    {
        *scratch = Pixmap::new(size.0, size.1);
    }
    if let Some(canvas) = scratch.as_mut() {
        canvas.fill(tiny_skia::Color::TRANSPARENT);
        draw(&mut canvas.as_mut());
        out.draw_pixmap(
            r.x,
            r.y,
            canvas.as_ref(),
            &tiny_skia::PixmapPaint::default(),
            tiny_skia::Transform::identity(),
            None,
        );
    }
}

/// `r` on whole logical pixels.
fn whole(r: Rect) -> niwoe_ui::Rect {
    niwoe_ui::Rect {
        x: r.x.round() as i32,
        y: r.y.round() as i32,
        width: r.w.round() as i32,
        height: r.h.round() as i32,
    }
}

/// An icon scaled into `r` (never up).
pub fn image(out: &mut PixmapMut, icon: &Pixmap, r: Rect) {
    niwoe_ui::effect::paint_image_contain(out, icon, whole(r));
}

/// An icon from the store, or a symbol while it is not there.
pub fn icon_or(
    out: &mut PixmapMut,
    icon: Option<&Arc<Pixmap>>,
    fallback: Symbol,
    color: Color,
    r: Rect,
    size: u32,
) {
    let side = size as f32;
    let inner = Rect::new(
        r.x + (r.w - side) / 2.0,
        r.y + (r.h - side) / 2.0,
        side,
        side,
    );
    match icon {
        Some(icon) => image(out, icon, inner),
        None => {
            let s = (size * 2 / 3).max(Controls::SYMBOL_SIZE);
            symbol(
                out,
                fallback,
                color,
                s,
                r.x + (r.w - s as f32) / 2.0,
                r.middle(),
            );
        }
    }
}

/// The 2 px accent ring of the keyboard focus, just inside `r`.
pub fn focus_ring(out: &mut PixmapMut, p: Palette, r: Rect, radius: f32) {
    let w = Controls::FOCUS_WIDTH as f32;
    if let Some(path) = rounded(
        r.x + w / 2.0,
        r.y + w / 2.0,
        r.w - w,
        r.h - w,
        radius - w / 2.0,
    ) {
        stroke(out, &path, p.accent, w);
    }
}

/// The round check of a chosen item; an empty ring when not chosen.
pub fn check(out: &mut PixmapMut, p: Palette, x: f32, middle: f32, chosen: bool) {
    let side = D.check_size as f32;
    let r = Rect::new(x, middle - side / 2.0, side, side);
    if chosen {
        round_fill(out, r, side / 2.0, p.accent);
        let s = Controls::SYMBOL_SIZE.min(D.check_size as u32 - 4);
        symbol(
            out,
            Symbol::Check,
            p.on_accent(),
            s,
            x + (side - s as f32) / 2.0,
            middle,
        );
    } else if let Some(path) = rounded(r.x + 0.75, r.y + 0.75, side - 1.5, side - 1.5, side / 2.0) {
        stroke(out, &path, FileDialog::selected(p), 1.5);
    }
}

/// A pill button: the main one in the accent, others in the quiet fill.
#[allow(clippy::too_many_arguments)]
pub fn pill(
    out: &mut PixmapMut,
    p: Palette,
    r: Rect,
    label: &str,
    main: bool,
    enabled: bool,
    hover: bool,
    pressed: bool,
) {
    let i = Interaction::DEFAULT;
    let (base, ink) = if main {
        (p.accent, p.on_accent())
    } else {
        (FileDialog::fill(p), p.text)
    };
    let color = match (enabled, pressed, hover) {
        (true, true, _) => i.pressed(base),
        (true, false, true) => i.hover(base),
        (false, _, _) => with_alpha(base, base.a / 2),
        _ => base,
    };
    round_fill(out, r, r.h / 2.0, color);
    let ink = if enabled {
        ink
    } else {
        with_alpha(ink, ink.a / 2)
    };
    text_centered(
        out,
        label,
        D.body_size,
        r.x + r.w / 2.0,
        r.y + (r.h - line_height(D.body_size)) / 2.0,
        ink,
    );
}

/// The switch for hidden files (track and knob) at `x`, centred on
/// `middle`.
pub fn switch(out: &mut PixmapMut, p: Palette, x: f32, middle: f32, on: bool) {
    let (w, h, k) = (
        D.toggle_width as f32,
        D.toggle_height as f32,
        D.toggle_knob as f32,
    );
    let track = Rect::new(x, middle - h / 2.0, w, h);
    let inset = (h - k) / 2.0;
    if on {
        round_fill(out, track, h / 2.0, p.accent);
        round_fill(
            out,
            Rect::new(track.right() - inset - k, middle - k / 2.0, k, k),
            k / 2.0,
            p.on_accent(),
        );
    } else {
        round_fill(out, track, h / 2.0, FileDialog::selected(p));
        round_fill(
            out,
            Rect::new(x + inset, middle - k / 2.0, k, k),
            k / 2.0,
            p.text_dim,
        );
    }
}

/// Key caps and their meaning in a row ("Strg L Ort eintippen").
pub fn hints(out: &mut PixmapMut, p: Palette, r: Rect, hints: &[(&[&'static str], &'static str)]) {
    let k = Keycap::DEFAULT;
    let size = k.text_size as f32;
    let cap_h = k.height as f32;
    let mut x = r.x;
    for (keys, meaning) in hints {
        for key in *keys {
            let key = niwoe_i18n::tr(key);
            let w = (niwoe_ui::measure_text(key, size).0 + 2 * k.pad_x).max(k.min_width) as f32;
            if x + w > r.right() {
                return;
            }
            let cap = Rect::new(x, r.middle() - cap_h / 2.0, w, cap_h);
            round_fill(out, cap, k.radius as f32, FileDialog::fill(p));
            text_centered(
                out,
                key,
                size,
                cap.x + w / 2.0,
                cap.y + (cap_h - line_height(size)) / 2.0,
                p.text,
            );
            x += w + k.gap as f32;
        }
        let meaning = niwoe_i18n::tr(meaning);
        let mw = niwoe_ui::measure_text(meaning, size).0 as f32;
        if x + mw > r.right() {
            return;
        }
        text_in(
            out,
            meaning,
            size,
            Rect::new(x, r.y, mw, r.h),
            D.nav_gap as f32,
            p.text_dim,
        );
        x += mw + (D.footer_pad + D.row_gap) as f32;
    }
}

/// The soft shadow of a raised card `r` (Elevation tokens), drawn under
/// it before the card itself.
pub fn shadow(out: &mut PixmapMut, r: Rect, radius: f32, e: niwoe_tokens::Elevation, light: bool) {
    let (w, h) = niwoe_ui::scale::logical_size(out.width(), out.height());
    niwoe_ui::draw_soft_shadow(
        out.data_mut(),
        w as i32,
        h as i32,
        r.x.round() as i32,
        r.y.round() as i32,
        r.w.round() as i32,
        r.h.round() as i32,
        radius,
        e.blur,
        e.alpha(light),
        e.offset_y,
        false,
    );
}
