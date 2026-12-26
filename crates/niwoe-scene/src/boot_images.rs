//! The pictures of the Plymouth theme `niwoe` (`system/plymouth/niwoe`),
//! drawn from the tokens with the login's own drawing, so the boot cannot
//! drift from the login and the lock screen: the wordmark as the login
//! draws it (`wordmark::render`, from `Brand::WORDMARK`), the bar of `Boot`, the password pill of
//! the lock screen (`LockScreen`) and the lines in the UI face.
//!
//! Plymouth knows no fonts or tokens; it shows these pictures. The example
//! `plymouth-images` writes them; a test checks the shipped ones against
//! this code. Every picture comes at scale 1 and 2 (`@2x`, for screens of
//! 1800 pixels height or more).

use niwoe_tokens::{Boot, Color, LockScreen, Typography};
use niwoe_ui::effect::Symbol;
use tiny_skia::{Pixmap, PixmapMut};

use crate::draw::{capsule, fill, line_height, rounded, stroke, symbol, text, with_alpha};

/// The scales drawn: 1 and 2 (`@2x`).
pub const SCALES: [u32; 2] = [1, 2];

/// The line under the password pill.
pub const ENCRYPTED: &str = "Der Datenträger ist verschlüsselt";
/// The lines under the bar while switching off and restarting.
pub const SHUTDOWN: &str = "Wird ausgeschaltet";
pub const REBOOT: &str = "Wird neu gestartet";

/// The file name of `stem` at `scale`: `track.png`, `track@2x.png`.
pub fn file_name(stem: &str, scale: u32) -> String {
    if scale == 1 {
        format!("{stem}.png")
    } else {
        format!("{stem}@{scale}x.png")
    }
}

/// The pictures without text, the wordmark among them: they need no font
/// and are the same on every machine.
pub fn shapes(scale: u32) -> Vec<(&'static str, Pixmap)> {
    let s = scale as f32;
    let boot = Boot::DEFAULT;
    let p = Boot::PALETTE;
    let bar = |width: i32, color: Color| pill(width as f32 * s, boot.bar_height as f32 * s, color);
    let lock = LockScreen::DEFAULT;
    let dot = lock.dot_size * s;
    [
        (
            "track",
            bar(boot.bar_width, with_alpha(p.text, boot.bar_track_alpha)),
        ),
        ("runner", bar(boot.bar_piece, boot.bar_color())),
        ("dot", pill(dot, dot, p.text)),
        ("password", password(s)),
        (
            "wordmark",
            crate::wordmark::render(boot.wordmark_height * s, boot.wordmark_colors()),
        ),
    ]
    .into_iter()
    .filter_map(|(name, picture)| Some((name, picture?)))
    .collect()
}

/// The folder of the pictures for a layout with square corners, in the theme.
/// The start image takes them in place of the round ones
/// (`system/dracut/90niwoe-boot/module-setup.sh`).
pub const SQUARE: &str = "square";

/// Those that differ there; bar and dots are round in every layout.
pub fn square_shapes(scale: u32) -> Vec<(&'static str, Pixmap)> {
    let picture = niwoe_tokens::corners::with_square(true, || password(scale as f32));
    picture.map(|p| ("password", p)).into_iter().collect()
}

/// The pictures with text: the lines in the active UI face (Inter, see
/// `niwoe_ui::set_ui_font`).
pub fn texts(scale: u32) -> Vec<(&'static str, Pixmap)> {
    let s = scale as f32;
    let dim = Boot::PALETTE.text_dim;
    let line = LockScreen::DEFAULT.line_size * s;
    let power = f32::from(Typography::DEFAULT.body_size) * s;
    [
        ("encrypted", text_line(ENCRYPTED, line, dim)),
        ("shutdown", text_line(SHUTDOWN, power, dim)),
        ("reboot", text_line(REBOOT, power, dim)),
    ]
    .into_iter()
    .filter_map(|(name, picture)| Some((name, picture?)))
    .collect()
}

/// A bar with fully rounded ends.
fn pill(w: f32, h: f32, color: Color) -> Option<Pixmap> {
    let mut out = Pixmap::new(w.ceil() as u32, h.ceil() as u32)?;
    fill(&mut out.as_mut(), &capsule(0.0, 0.0, w, h)?, color);
    Some(out)
}

/// The lock screen's password pill without a card: its fill, the focus
/// ring around it and the lock symbol. The dots are their own picture;
/// `niwoe.script` places them at `field_padding + field_icon_size +
/// field_icon_gap` from the pill's left edge, `dot_size + dot_gap` apart.
fn password(s: f32) -> Option<Pixmap> {
    let t = LockScreen::DEFAULT;
    let p = Boot::PALETTE;
    let ring = (t.ring_offset + t.ring_width) * s;
    let (w, h) = (t.card_width as f32 * s, t.field_height as f32 * s);
    let mut out = Pixmap::new(
        (w + 2.0 * ring).ceil() as u32,
        (h + 2.0 * ring).ceil() as u32,
    )?;
    let mut pm = out.as_mut();
    fill(
        &mut pm,
        &rounded(ring, ring, w, h, h / 2.0)?,
        with_alpha(p.text, t.fill_alpha),
    );
    // The ring's middle line, as the lock screen strokes it.
    let c = (t.ring_offset + t.ring_width / 2.0) * s;
    let (o, rw, rh) = (ring - c, w + 2.0 * c, h + 2.0 * c);
    stroke(
        &mut pm,
        &rounded(o, o, rw, rh, rh / 2.0)?,
        p.accent,
        t.ring_width * s,
    );
    symbol(
        &mut pm,
        Symbol::Lock,
        p.text_dim,
        (t.field_icon_size as f32 * s).round() as u32,
        ring + t.field_padding as f32 * s,
        ring + h / 2.0,
    );
    Some(out)
}

/// One line of text in its line box, as wide as the text and one pixel on
/// each side.
fn text_line(s: &str, size: f32, color: Color) -> Option<Pixmap> {
    let (w, _) = niwoe_ui::measure_text(s, size);
    let mut out = Pixmap::new(w.max(0) as u32 + 2, line_height(size).ceil() as u32)?;
    let mut pm: PixmapMut = out.as_mut();
    text(&mut pm, s, size, 1.0, 0.0, color);
    Some(out)
}

#[cfg(test)]
#[path = "boot_images_tests.rs"]
mod tests;
