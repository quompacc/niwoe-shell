//! Drawing pieces NIWOE's own windows share (file dialog, music): the
//! rectangle, fills for rest, hover, pressed and chosen, text cut to its
//! room, a clipped area, the focus ring, a button's ground.

use niwoe_tokens::{Color, Controls, Elevation, FileDialog, Palette, Radius};
use niwoe_ui::effect::Symbol;
use tiny_skia::{Pixmap, PixmapMut};

use crate::draw::{capsule, fill, line_height, rounded, stroke, symbol, text};

/// A rectangle in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect {
            x,
            y,
            w: w.max(0.0),
            h: h.max(0.0),
        }
    }

    pub fn contains(&self, x: f64, y: f64) -> bool {
        let (x, y) = (x as f32, y as f32);
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn middle(&self) -> f32 {
        self.y + self.h / 2.0
    }
}

/// See [`Palette::state_fill`].
pub fn state_fill(p: Palette, chosen: bool, hover: bool, pressed: bool) -> Option<Color> {
    p.state_fill(chosen, hover, pressed)
}

/// A rounded fill, if the rectangle is not empty.
pub fn round_fill(out: &mut PixmapMut, r: Rect, radius: f32, color: Color) {
    if let Some(path) = rounded(r.x, r.y, r.w, r.h, radius) {
        fill(out, &path, color);
    }
}

/// A fill with round ends in every layout ([`capsule`]).
pub fn capsule_fill(out: &mut PixmapMut, r: Rect, color: Color) {
    if let Some(path) = capsule(r.x, r.y, r.w, r.h) {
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

/// [`text_fit`] for the name of a file with something after it: what is too
/// long goes out of the middle, for the ending says what kind of file it is.
pub fn file_fit(
    out: &mut PixmapMut,
    name: &str,
    more: &str,
    size: f32,
    (x, top): (f32, f32),
    room: f32,
    color: Color,
) {
    let end = name.rfind('.').filter(|i| name.len() - i <= 12);
    let (stem, end) = name.split_at(end.unwrap_or(name.len()));
    let end = format!("{end}{more}");
    let after = niwoe_ui::measure_text(&end, size).0 as f32;
    let whole = format!("{stem}{end}");
    if after >= room || niwoe_ui::measure_text(&whole, size).0 as f32 <= room {
        return text_fit(out, &whole, size, x, top, room, color);
    }
    let cut = niwoe_ui::truncate_to_fit(stem, (room - after) as i32, size);
    text(out, &format!("{cut}{end}"), size, x, top, color);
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
pub fn whole(r: Rect) -> niwoe_ui::Rect {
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

/// A line along the inside of `r`.
pub fn rim(out: &mut PixmapMut, r: Rect, radius: f32, color: Color) {
    let width = Controls::BORDER as f32;
    niwoe_ui::paint_edge(out, whole(r), radius.round() as i32, color, width);
}

/// The switch for hidden files (track and knob) at `x`, centred on
/// `middle`.
pub fn switch(out: &mut PixmapMut, p: Palette, x: f32, middle: f32, on: bool) {
    let (w, h, k) = (
        FileDialog::DEFAULT.toggle_width as f32,
        FileDialog::DEFAULT.toggle_height as f32,
        FileDialog::DEFAULT.toggle_knob as f32,
    );
    let track = Rect::new(x, middle - h / 2.0, w, h);
    let inset = (h - k) / 2.0;
    if on {
        capsule_fill(out, track, p.accent);
        capsule_fill(
            out,
            Rect::new(track.right() - inset - k, middle - k / 2.0, k, k),
            p.on_accent(),
        );
    } else {
        capsule_fill(out, track, p.control().groove);
        niwoe_ui::paint_capsule_edge(out, whole(track), p.text_dim, Controls::BORDER as f32);
        capsule_fill(
            out,
            Rect::new(x + inset, middle - k / 2.0, k, k),
            p.text_dim,
        );
    }
}

/// The ground of a button at rest, under the pointer or pressed, with the
/// rim that tells it from a plain surface.
pub fn button_ground(
    out: &mut PixmapMut,
    p: Palette,
    r: Rect,
    radius: f32,
    (hover, pressed): (bool, bool),
) {
    let skin = p.control();
    let fill = match (hover, pressed) {
        (_, true) => skin.pressed,
        (true, false) => skin.hover,
        _ => skin.rest,
    };
    round_fill(out, r, radius, fill);
    rim(out, r, radius, skin.rim);
}

/// The soft shadow of a raised card `r` (Elevation tokens), drawn under
/// it before the card itself.
pub fn shadow(out: &mut PixmapMut, r: Rect, radius: f32, e: Elevation, light: bool) {
    let size = niwoe_ui::scale::logical_size(out.width(), out.height());
    let caster = niwoe_ui::Rect {
        x: r.x.round() as i32,
        y: r.y.round() as i32,
        width: r.w.round() as i32,
        height: r.h.round() as i32,
    };
    niwoe_ui::cast_shadow(out.data_mut(), size, caster, radius, (e, light), false);
}

/// tiny-skia draws RGBA; the buffer is BGRA.
pub fn swap_channels(pixels: &mut [u8]) {
    for px in pixels.as_chunks_mut::<4>().0.iter_mut() {
        px.swap(0, 2);
    }
}

/// Everything that lies above a window's content: menus, sheets, words at
/// the lower edge. One card for all programs, so none has a rim, corners or
/// a shadow of its own.
pub fn raised(out: &mut PixmapMut, r: Rect, style: &crate::Style) {
    let p = style.palette;
    let radius = Radius::DEFAULT.xl as f32;
    shadow(out, r, radius, Elevation::ISLAND, style.light);
    round_fill(out, r, radius, p.surface_alt);
    rim(out, r, radius, FileDialog::selected(p));
}

/// A thin line between two parts of a window.
pub fn hairline(out: &mut PixmapMut, p: Palette, r: Rect) {
    round_fill(out, r, 0.0, FileDialog::selected(p));
}

/// The column at the left of a window, with its edge.
pub fn side_ground(out: &mut PixmapMut, p: Palette, area: Rect) {
    round_fill(out, area, 0.0, FileDialog::sidebar(p));
    let edge = Rect::new(area.right() - 1.0, area.y, 1.0, area.h);
    hairline(out, p, edge);
}

/// The handle of a scrollbar; `lit` while the pointer has to do with it.
pub fn scroll_handle(out: &mut PixmapMut, p: Palette, r: Rect, lit: bool) {
    let color = if lit {
        p.text_dim
    } else {
        FileDialog::selected(p)
    };
    capsule_fill(out, r, color);
}

/// A symbol in the middle of a round button.
pub fn sign_in(out: &mut PixmapMut, sign: Symbol, ink: Color, size: u32, r: Rect) {
    let x = r.x + (r.w - size as f32) / 2.0;
    symbol(out, sign, ink, size, x, r.middle());
}
