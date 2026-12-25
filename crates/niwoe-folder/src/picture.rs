//! A folder as the file manager and the file dialog draw it: filled, in
//! the accent, with a sign on its front that says what it is for.

use niwoe_scene::draw::{fill, symbol};
use niwoe_scene::kit::{round_fill, Rect};
use niwoe_tokens::{Files, Palette};
use niwoe_ui::effect::Symbol;
use tiny_skia::{Path, PathBuilder, PixmapMut};

use super::theme::Theme;

const M: Files = Files::DEFAULT;

pub fn sign_of(theme: Theme) -> Symbol {
    match theme {
        Theme::Desktop => Symbol::Monitor,
        Theme::Documents => Symbol::Document,
        Theme::Downloads => Symbol::Download,
        Theme::Music => Symbol::Music,
        Theme::Pictures => Symbol::Image,
        Theme::Videos => Symbol::Video,
        Theme::Templates => Symbol::Copy,
        Theme::Public => Symbol::Globe,
        Theme::Projects => Symbol::Code,
    }
}

/// The width of a folder `height` high.
pub fn width(height: f32) -> f32 {
    (height * M.folder_shape).round()
}

/// A folder `height` high, its left edge at `x`, centred on `middle`.
pub fn folder(
    out: &mut PixmapMut,
    p: Palette,
    theme: Option<Theme>,
    height: f32,
    x: f32,
    middle: f32,
) {
    let (w, y) = (width(height), (middle - height / 2.0).round());
    if let Some(back) = back(x, y, w, height) {
        fill(out, &back, Files::folder_deep(p));
    }
    let top = (height * M.folder_front).round();
    let front = Rect::new(x, y + top, w, height - top);
    round_fill(out, front, height * M.folder_corner, p.accent);
    if let Some(theme) = theme {
        // In a row the sign needs all the room there is to be read.
        let small = height <= M.row_folder as f32;
        let share = if small {
            M.folder_sign_row
        } else {
            M.folder_sign
        };
        let size = (front.h * share).round();
        let left = x + (w - size) / 2.0;
        let ink = Files::folder_ink(p);
        symbol(out, sign_of(theme), ink, size as u32, left, front.middle());
    }
}

/// The back with its tab at the left.
fn back(x: f32, y: f32, w: f32, h: f32) -> Option<Path> {
    let r = h * M.folder_corner;
    let (tab, step) = (w * M.folder_tab, h * M.folder_step);
    let (right, bottom, low) = (x + w, y + h, y + step);
    let mut b = PathBuilder::new();
    b.move_to(x, y + r);
    b.quad_to(x, y, x + r, y);
    b.line_to(x + tab - r, y);
    b.quad_to(x + tab, y, x + tab + step / 2.0, y + step / 2.0);
    b.quad_to(x + tab + step, low, x + tab + step + r, low);
    b.line_to(right - r, low);
    b.quad_to(right, low, right, low + r);
    b.line_to(right, bottom - r);
    b.quad_to(right, bottom, right - r, bottom);
    b.line_to(x + r, bottom);
    b.quad_to(x, bottom, x, bottom - r);
    b.close();
    b.finish()
}
