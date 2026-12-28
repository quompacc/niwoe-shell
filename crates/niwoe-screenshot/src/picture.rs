//! One frame of the tool on one screen: the veiled picture, what is chosen
//! lying free with its frame, the pills and the control bar. Allocates
//! nothing: the texts that change are written into the caller's buffers.

use niwoe_i18n::{t, tr};
use std::fmt::Write as _;

use niwoe_tokens::{Elevation, Screenshot};
use tiny_skia::Pixmap;

use crate::bar::{self, Bar, Button, Part, Room, CAPTION, LABEL};
use crate::frozen::{copy_rect, Frozen};
use crate::geometry::{Handle, Rect};
use crate::paint::{Canvas, Ink};
use crate::session::{Kind, Session, Target};
use crate::symbols::Glyph;

const T: Screenshot = Screenshot::DEFAULT;

/// Everything one frame shows besides the session.
pub struct Scene<'a> {
    pub session: &'a Session,
    /// The bar of this screen; `None` on the other screens, which only
    /// show the veil.
    pub bar: Option<&'a Bar>,
    pub scale: f32,
    pub ink: &'a Ink,
    /// The glass tint's cover over this picture.
    pub cover: u8,
    /// "DP-1 · 1920 × 1080".
    pub screen_label: &'a str,
    /// The button under the pointer.
    pub hover: Option<Button>,
}

/// Reused text buffers, so a frame allocates nothing once they have grown.
#[derive(Default)]
pub struct Scratch {
    a: String,
    b: String,
}

/// Draw the frame into `out` (the frozen picture's size).
pub fn render(out: &mut Pixmap, frozen: &Frozen, scene: &Scene, scratch: &mut Scratch) {
    let session = scene.session;
    let pointer = session.pointer;
    out.data_mut()
        .copy_from_slice(frozen.veiled(pointer).data());
    let Some(bar) = scene.bar else {
        return;
    };
    let scale = f64::from(scene.scale);
    if let Some(chosen) = session.chosen_rect() {
        copy_rect(out, frozen.picture(pointer), chosen.scaled(scale));
    }
    let ink = scene.ink;
    let mut c = Canvas {
        pm: out.as_mut(),
        scale: scene.scale,
    };
    match session.target {
        Target::Area => area_marks(&mut c, scene, bar, frozen, scratch),
        Target::Window => window_marks(&mut c, scene, frozen, scratch),
        Target::Screen => {
            let w = T.screen_frame_width as f32;
            c.frame(session.area.bounds, 0.0, w, -w, ink.accent);
        }
    }
    hint(&mut c, scene, bar, frozen);
    draw_bar(&mut c, scene, bar, frozen);
}

fn area_marks(c: &mut Canvas, scene: &Scene, bar: &Bar, frozen: &Frozen, scratch: &mut Scratch) {
    let ink = scene.ink;
    let sel = scene.session.area.selection;
    c.frame(sel, 0.0, T.frame_width as f32, 0.0, ink.accent);
    let size = T.handle_size;
    for handle in Handle::ALL {
        let (x, y) = handle.point(sel);
        let r = Rect::new(x - size / 2, y - size / 2, size, size);
        c.capsule_out(r, T.handle_ring, ink.accent);
        c.capsule(r, ink.handle);
    }
    // "800 × 450  bei 520, 214" below the selection's right end; above it
    // when there is no room before the bar, inside it as a last resort.
    scratch.a.clear();
    scratch.b.clear();
    let _ = write!(scratch.a, "{} × {}", sel.w, sel.h);
    let _ = write!(scratch.b, "{} {}, {}", t!("at"), sel.x, sel.y);
    let w = pill_width(c, &scratch.a, &scratch.b);
    let h = T.pill_height;
    let bounds = scene.session.area.bounds;
    let mut y = sel.bottom() + T.measure_gap;
    let limit = bar.rect.y - T.hint_gap - T.pill_height - T.hint_gap;
    if y + h > limit {
        y = sel.y - T.measure_gap - h;
        if y < bounds.y {
            y = sel.bottom() - T.measure_gap - h;
        }
    }
    let x = (sel.right() - w).clamp(bounds.x, (bounds.right() - w).max(bounds.x));
    let pill = Rect::new(x, y, w, h);
    pill_texts(c, scene, frozen, pill, &scratch.a, &scratch.b, None);
}

fn window_marks(c: &mut Canvas, scene: &Scene, frozen: &Frozen, scratch: &mut Scratch) {
    let ink = scene.ink;
    let Some(window) = scene.session.windows.chosen() else {
        return;
    };
    let r = window.rect;
    c.frame(
        r,
        T.window_frame_radius as f32,
        T.frame_width as f32,
        T.window_frame_gap as f32,
        ink.accent,
    );
    scratch.a.clear();
    scratch.b.clear();
    let name = if window.app_id.is_empty() {
        t!("Window")
    } else {
        window.app_id.as_str()
    };
    let _ = write!(scratch.a, "{name}");
    // The title, cut at its end to the window's width, then the size.
    let room = (r.w - 2 * T.pill_padding - T.symbol_size as i32 - 2 * T.pill_gap) as f32
        - c.measure(&scratch.a, LABEL);
    if !window.title.is_empty() && window.title != window.app_id {
        let _ = write!(scratch.b, "{}", window.title);
        let size_w = c.measure(" · 0000 × 0000", CAPTION);
        let mut cut = false;
        while !scratch.b.is_empty() && c.measure(&scratch.b, CAPTION) + size_w > room {
            scratch.b.pop();
            cut = true;
        }
        if cut {
            scratch.b.push('…');
        }
        scratch.b.push_str(" · ");
    }
    let _ = write!(scratch.b, "{} × {}", r.w, r.h);
    let w = pill_width(c, &scratch.a, &scratch.b) + T.symbol_size as i32 + T.pill_gap;
    let pill = Rect::new(
        r.x + (r.w - w) / 2,
        r.y + (r.h - T.pill_height) / 2,
        w,
        T.pill_height,
    );
    pill_texts(
        c,
        scene,
        frozen,
        pill,
        &scratch.a,
        &scratch.b,
        Some(Glyph::Window),
    );
}

fn pill_width(c: &Canvas, strong: &str, quiet: &str) -> i32 {
    (c.measure(strong, LABEL) + c.measure(quiet, CAPTION)).ceil() as i32
        + T.pill_gap
        + 2 * T.pill_padding
}

#[allow(clippy::too_many_arguments)]
fn pill_texts(
    c: &mut Canvas,
    scene: &Scene,
    frozen: &Frozen,
    pill: Rect,
    strong: &str,
    quiet: &str,
    glyph: Option<Glyph>,
) {
    let ink = scene.ink;
    c.glass(
        pill,
        pill.h as f32 / 2.0,
        Elevation::ISLAND,
        ink,
        scene.cover,
        &frozen.blurred,
    );
    let mut x = (pill.x + T.pill_padding) as f32;
    if let Some(glyph) = glyph {
        c.glyph(glyph, x, pill, T.symbol_size as f32, ink.text);
        x += (T.symbol_size as i32 + T.pill_gap) as f32;
    }
    c.text(strong, x, pill, LABEL, ink.text);
    x += c.measure(strong, LABEL) + T.pill_gap as f32;
    c.text(quiet, x, pill, CAPTION, ink.dim);
}

fn hint(c: &mut Canvas, scene: &Scene, bar: &Bar, frozen: &Frozen) {
    let ink = scene.ink;
    let (items, lead) = bar::hints(scene.session);
    let lead = lead.then_some(scene.screen_label);
    let measure = |t: &str, size: f32| c.measure(t, size).round() as i32;
    let rect = bar::hint_rect(bar, items, lead, &measure);
    c.glass(
        rect,
        rect.h as f32 / 2.0,
        Elevation::ISLAND,
        ink,
        scene.cover,
        &frozen.blurred,
    );
    let mut x = (rect.x + T.pill_padding) as f32;
    if let Some(lead) = lead {
        c.text(lead, x, rect, CAPTION, ink.text);
        x += c.measure(lead, CAPTION) + T.hint_item_gap as f32;
    }
    for item in items {
        let item = tr(item);
        c.text(item, x, rect, CAPTION, ink.dim);
        x += c.measure(item, CAPTION) + T.hint_item_gap as f32;
    }
}

fn draw_bar(c: &mut Canvas, scene: &Scene, bar: &Bar, frozen: &Frozen) {
    let ink = scene.ink;
    c.glass(
        bar.rect,
        bar.rect.h as f32 / 2.0,
        Elevation::CARD,
        ink,
        scene.cover,
        &frozen.blurred,
    );
    for placed in &bar.parts {
        let r = placed.rect;
        match placed.part {
            Part::Group => c.fill(r, r.h as f32 / 2.0, ink.fill),
            Part::Divider => c.fill(r, 0.0, ink.line),
            Part::Cap(label) => {
                c.cap(label, r.x as f32, r, None, ink);
            }
            Part::Button(b) => button(c, scene, bar, b, r),
        }
    }
}

fn button(c: &mut Canvas, scene: &Scene, bar: &Bar, b: Button, r: Rect) {
    let ink = scene.ink;
    let session = scene.session;
    let kind = session.kind;
    let (label, cap) = b.texts(kind);
    let size = T.symbol_size as f32;
    let radius = r.h as f32 / 2.0;
    let chosen = match b {
        Button::Target(t) => session.target == t,
        Button::Kind(k) => kind == k,
        _ => false,
    };
    if chosen {
        c.fill(r, radius, ink.selected);
    } else if scene.hover == Some(b) && !matches!(b, Button::Shutter) {
        c.fill(r, radius, ink.fill);
    }
    let labelled = b.labelled(bar.room);
    let capped = bar.room != Room::Tight;
    match b {
        Button::Kind(k) => {
            let glyph = if k == Kind::Photo {
                Glyph::Photo
            } else {
                Glyph::Video
            };
            c.glyph(
                glyph,
                r.x as f32 + (r.w as f32 - size) / 2.0,
                r,
                size,
                ink.text,
            );
        }
        Button::Target(t) => {
            let glyph = match t {
                Target::Area => Glyph::Area,
                Target::Screen => Glyph::Screen,
                Target::Window => Glyph::Window,
            };
            let mut x = (r.x + T.segment_pad_left) as f32;
            c.glyph(glyph, x, r, size, ink.text);
            x += size + T.item_gap as f32;
            if labelled {
                c.text(label, x, r, LABEL, ink.text);
                x += c.measure(label, LABEL) + T.item_gap as f32;
            }
            if capped {
                c.cap(cap, x, r, None, ink);
            }
        }
        Button::Copy => {
            let mut x = (r.x + T.segment_pad_left) as f32;
            c.glyph(Glyph::Copy, x, r, size, ink.text);
            x += size + T.item_gap as f32;
            if labelled {
                c.text(label, x, r, LABEL, ink.text);
                x += c.measure(label, LABEL) + T.item_gap as f32;
            }
            if capped {
                c.cap(cap, x, r, None, ink);
            }
        }
        Button::Pointer | Button::Sound => {
            let (glyph, on) = if b == Button::Pointer {
                (Glyph::Pointer, session.pointer)
            } else {
                (Glyph::Sound, session.audio)
            };
            let mut x = (r.x + T.segment_pad_left) as f32;
            c.glyph(glyph, x, r, size, ink.text);
            x += size + T.item_gap as f32;
            if labelled {
                c.text(label, x, r, LABEL, ink.text);
                x += c.measure(label, LABEL) + T.item_gap as f32;
            }
            c.switch(on, x, r, ink);
            x += (T.switch_width + T.item_gap) as f32;
            if capped {
                c.cap(cap, x, r, None, ink);
            }
        }
        Button::Shutter => {
            let (bg, fg, glyph) = match kind {
                Kind::Photo => (ink.accent, ink.on_accent, Glyph::Photo),
                Kind::Video => (ink.error, ink.on_error, Glyph::Dot),
                Kind::Share => (ink.accent, ink.on_accent, Glyph::Screen),
            };
            c.fill(r, radius, bg);
            let mut x = (r.x + T.shutter_pad_left) as f32;
            c.glyph(glyph, x, r, size, fg);
            x += size + T.shutter_gap as f32;
            c.text(label, x, r, LABEL, fg);
            x += c.measure(label, LABEL) + T.shutter_gap as f32;
            if capped {
                c.cap(cap, x, r, Some(fg), ink);
            }
        }
        Button::Cancel => {
            let mut x = (r.x + T.cancel_pad_left) as f32;
            c.glyph(Glyph::Close, x, r, size, ink.dim);
            x += size + T.item_gap as f32;
            if capped {
                c.cap(cap, x, r, None, ink);
            }
        }
    }
}
