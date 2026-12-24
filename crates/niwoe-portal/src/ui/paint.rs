//! Small drawing pieces the dialog's parts share: fills for rest, hover,
//! pressed and chosen, text cut to its room, an item's mark, pills, the
//! focus ring, the check circle and the switch.

use std::sync::Arc;

use niwoe_scene::draw::{capsule, line_height, stroke, symbol, text_centered, with_alpha};
use niwoe_scene::Style;
use niwoe_tokens::{Color, Controls, FileDialog, Hub, Interaction, Palette};
use niwoe_ui::effect::Symbol;
use tiny_skia::{Pixmap, PixmapMut};

use super::layout::Rect;

pub use niwoe_scene::kit::{
    button_ground, clipped, focus_ring, image, round_fill, shadow, state_fill, text_fit, text_in,
};
use niwoe_scene::kit::{capsule_fill, rim};

const D: FileDialog = FileDialog::DEFAULT;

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

/// The round check of a chosen item; an empty ring when not chosen.
pub fn check(out: &mut PixmapMut, p: Palette, x: f32, middle: f32, chosen: bool) {
    let side = D.check_size as f32;
    let r = Rect::new(x, middle - side / 2.0, side, side);
    if chosen {
        capsule_fill(out, r, p.accent);
        let s = Controls::SYMBOL_SIZE.min(D.check_size as u32 - 4);
        symbol(
            out,
            Symbol::Check,
            p.on_accent(),
            s,
            x + (side - s as f32) / 2.0,
            middle,
        );
    } else if let Some(path) = capsule(r.x + 0.75, r.y + 0.75, side - 1.5, side - 1.5) {
        stroke(out, &path, FileDialog::selected(p), 1.5);
    }
}

/// A button: the main one in the accent, others in the look of a control.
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
    let radius = D.nav_radius as f32;
    if main {
        let color = match (enabled, pressed, hover) {
            (true, true, _) => i.pressed(p.accent),
            (true, false, true) => i.hover(p.accent),
            (false, _, _) => with_alpha(p.accent, p.accent.a / 2),
            _ => p.accent,
        };
        round_fill(out, r, radius, color);
        rim(out, r, radius, p.control().main_rim);
    } else if enabled {
        button_ground(out, p, r, radius, (hover, pressed));
    } else {
        round_fill(out, r, radius, p.control().groove);
    }
    let ink = if main { p.on_accent() } else { p.text };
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
        capsule_fill(out, track, p.accent);
        capsule_fill(
            out,
            Rect::new(track.right() - inset - k, middle - k / 2.0, k, k),
            p.on_accent(),
        );
    } else {
        capsule_fill(out, track, p.control().groove);
        niwoe_ui::paint_capsule_edge(
            out,
            niwoe_scene::kit::whole(track),
            p.text_dim,
            Controls::BORDER as f32,
        );
        capsule_fill(
            out,
            Rect::new(x + inset, middle - k / 2.0, k, k),
            p.text_dim,
        );
    }
}
