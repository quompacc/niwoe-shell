// The polkit password dialog, drawn with tiny-skia straight into the
// shared-memory buffer. Pure, no Wayland here.
//
// It speaks the lock card's language (`niwoe-scene`, approved draft "NIWOE
// Boot und Login"): a glass card with frame and the cards' soft shadow, a
// round accent cushion, the password pill with focus ring and button, one
// line of help or error below. Sizes in `niwoe_tokens::AuthDialog` and
// `LockScreen`, colours and radii from the active theme.
//
// The glass is the opaque kind (`Backdrop::Unblurred`): the dialog asks for
// no blur, so nothing behind it shows through and no window can dress up
// as part of it.

use niwoe_config::{ThemeConfig, ThemeSurface};
use niwoe_scene::draw::{fill, line_height, rounded, stroke, symbol, text, with_alpha};
use niwoe_scene::{paint_line, paint_pill, FieldText, Style, Tone};
use niwoe_tokens::{glass_alpha, AuthDialog, Backdrop, Elevation, LockScreen};
use niwoe_ui::effect::Symbol;
use tiny_skia::PixmapMut;

use crate::details::Section;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Idle,
    Checking,
    Failed,
}

pub struct View<'a> {
    pub title: &'a str,
    /// "Anmelden als eduard".
    pub subline: &'a str,
    /// Polkit's message, wrapped once per request ([`message_lines`]).
    pub message: &'a [String],
    pub password_len: usize,
    pub status: Status,
    pub hint: &'a str,
    pub details: &'a [Section],
}

/// Room around the card for its shadow; the surface is this much larger
/// on every side.
pub const SHADOW_PAD: i32 = Elevation::CARD.outer_extent();

/// Width of the text column inside the card.
pub fn content_width() -> f32 {
    let d = AuthDialog::DEFAULT;
    (d.card_width - 2 * LockScreen::DEFAULT.card_padding) as f32
}

/// Width of a line inside the detail box.
pub fn detail_width() -> f32 {
    content_width() - 2.0 * AuthDialog::DEFAULT.detail_padding as f32
}

/// Polkit's message wrapped to the card, cut with "…" after
/// `message_max_lines`. Done once per request, not per frame.
pub fn message_lines(message: &str) -> Vec<String> {
    let d = AuthDialog::DEFAULT;
    wrap_text(
        d.message_size,
        message,
        content_width(),
        d.message_max_lines,
    )
}

fn message_height(lines: usize) -> f32 {
    let d = AuthDialog::DEFAULT;
    if lines == 0 {
        return 0.0;
    }
    lines as f32 * line_height(d.message_size)
        + (lines - 1) as f32 * d.message_line_gap as f32
        + d.block_gap as f32
}

fn details_height(details: &[Section]) -> f32 {
    let d = AuthDialog::DEFAULT;
    if details.is_empty() {
        return 0.0;
    }
    let value = line_height(d.detail_value_size) + d.detail_line_gap as f32;
    let blocks: f32 = details
        .iter()
        .map(|s| {
            line_height(d.detail_label_size)
                + d.detail_line_gap as f32
                + s.lines.len() as f32 * value
        })
        .sum();
    blocks
        + (details.len() - 1) as f32 * d.detail_section_gap as f32
        + 2.0 * d.detail_padding as f32
        + d.block_gap as f32
}

/// Width and height of the card for this content.
pub fn card_size(message: usize, details: &[Section]) -> (u32, u32) {
    let d = AuthDialog::DEFAULT;
    let t = LockScreen::DEFAULT;
    let h = 2.0 * t.card_padding as f32
        + t.avatar_size as f32
        + d.block_gap as f32
        + message_height(message)
        + details_height(details)
        + t.field_height as f32
        + t.field_line_gap as f32
        + line_height(t.line_size);
    (d.card_width as u32, h.ceil() as u32)
}

/// Width and height of the surface: the card and its shadow margin.
pub fn surface_size(message: usize, details: &[Section]) -> (u32, u32) {
    let (w, h) = card_size(message, details);
    let pad = 2 * SHADOW_PAD as u32;
    (w + pad, h + pad)
}

/// Render the dialog into `pixels` (`width`×`height`, BGRA premultiplied,
/// as `wl_shm` ARGB8888 wants it). Allocates nothing.
pub fn render(pixels: &mut [u8], width: u32, height: u32, theme: &ThemeConfig, view: &View<'_>) {
    let n = (width * height * 4) as usize;
    let Some(buf) = pixels.get_mut(..n) else {
        return;
    };
    buf.fill(0);
    let style = Style::from_theme(theme);
    let p = style.palette;
    let d = AuthDialog::DEFAULT;
    let t = LockScreen::DEFAULT;
    let (cw, ch) = card_size(view.message.len(), view.details);
    let (cx, cy) = (SHADOW_PAD as f32, SHADOW_PAD as f32);
    let (cw, ch) = (cw as f32, ch as f32);

    let card = Elevation::CARD;
    niwoe_ui::draw_soft_shadow(
        buf,
        width as i32,
        height as i32,
        SHADOW_PAD,
        SHADOW_PAD,
        cw as i32,
        ch as i32,
        style.card_radius,
        card.blur,
        card.alpha(style.light),
        card.offset_y,
        true,
    );
    let Some(mut out) = PixmapMut::from_bytes(buf, width, height) else {
        return;
    };
    let out = &mut out;
    if let Some(glass) = rounded(cx, cy, cw, ch, style.card_radius) {
        fill(
            out,
            &glass,
            with_alpha(p.surface, glass_alpha(p, Backdrop::Unblurred)),
        );
        stroke(out, &glass, style.frame, 1.0);
    }

    // Header: the lock in an accent cushion, the title, who confirms.
    let pad = t.card_padding as f32;
    let (ax, ay, avatar) = (cx + pad, cy + pad, t.avatar_size as f32);
    if let Some(circle) = rounded(ax, ay, avatar, avatar, avatar / 2.0) {
        fill(out, &circle, with_alpha(p.accent, t.accent_alpha));
    }
    let icon = d.header_icon_size;
    symbol(
        out,
        Symbol::Lock,
        p.accent,
        icon,
        ax + (avatar - icon as f32) / 2.0,
        ay + avatar / 2.0,
    );
    let name_x = ax + avatar + t.avatar_gap as f32;
    let lines = line_height(d.title_size) + t.name_line_gap as f32 + line_height(t.line_size);
    let name_top = ay + (avatar - lines) / 2.0;
    text(out, view.title, d.title_size, name_x, name_top, p.text);
    text(
        out,
        view.subline,
        t.line_size,
        name_x,
        name_top + line_height(d.title_size) + t.name_line_gap as f32,
        p.text_dim,
    );

    // Polkit's message.
    let left = cx + pad;
    let mut y = ay + avatar + d.block_gap as f32;
    for line in view.message {
        text(out, line, d.message_size, left, y, p.text);
        y += line_height(d.message_size) + d.message_line_gap as f32;
    }
    if !view.message.is_empty() {
        y += d.block_gap as f32 - d.message_line_gap as f32;
    }

    // What will run, in a quiet box.
    if !view.details.is_empty() {
        let box_h = details_height(view.details) - d.block_gap as f32;
        let radius = theme.decorations.surface_radius(ThemeSurface::Control);
        if let Some(quiet) = rounded(left, y, content_width(), box_h, radius) {
            fill(out, &quiet, with_alpha(p.text, t.fill_alpha));
        }
        let inner = left + d.detail_padding as f32;
        let mut line_y = y + d.detail_padding as f32;
        for section in view.details {
            text(
                out,
                section.label,
                d.detail_label_size,
                inner,
                line_y,
                p.text_dim,
            );
            line_y += line_height(d.detail_label_size) + d.detail_line_gap as f32;
            for value in &section.lines {
                text(out, value, d.detail_value_size, inner, line_y, p.text);
                line_y += line_height(d.detail_value_size) + d.detail_line_gap as f32;
            }
            line_y += d.detail_section_gap as f32;
        }
        y += box_h + d.block_gap as f32;
    }

    // The password pill and the line below it.
    let field_h = t.field_height as f32;
    let field = if view.password_len == 0 && view.status != Status::Checking {
        FieldText::Placeholder("Passwort")
    } else {
        FieldText::Dots(view.password_len)
    };
    let failed = view.status == Status::Failed;
    paint_pill(
        out,
        &style,
        (left, y, content_width(), field_h),
        field,
        failed,
    );
    let (line, tone) = match view.status {
        Status::Idle => (view.hint, Tone::Dim),
        Status::Checking => ("Wird geprüft …", Tone::Dim),
        Status::Failed => ("Falsches Passwort", Tone::Error),
    };
    paint_line(
        out,
        &style,
        left,
        y + field_h + t.field_line_gap as f32,
        line,
        tone,
    );

    // tiny-skia draws RGBA; the buffer is BGRA.
    for px in buf_chunks(pixels, n) {
        px.swap(0, 2);
    }
}

fn buf_chunks(pixels: &mut [u8], n: usize) -> impl Iterator<Item = &mut [u8; 4]> {
    pixels[..n].as_chunks_mut::<4>().0.iter_mut()
}

// ── text ─────────────────────────────────────────────────────────────────────

pub struct TextMetrics {
    pub total_advance: f32,
}

pub fn measure_text(size: f32, text: &str) -> TextMetrics {
    let (width, _) = niwoe_ui::measure_text(text, size);
    TextMetrics {
        total_advance: width as f32,
    }
}

fn wrap_text(size: f32, text: &str, max_w: f32, max_lines: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        let candidate = if current.is_empty() {
            word.to_string()
        } else {
            format!("{} {}", current, word)
        };
        if measure_text(size, &candidate).total_advance > max_w && !current.is_empty() {
            lines.push(current.clone());
            if lines.len() == max_lines {
                let mut last = lines.pop().unwrap();
                last.push_str(" …");
                lines.push(last);
                return lines;
            }
            current = word.to_string();
        } else {
            current = candidate;
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

#[cfg(test)]
#[path = "ui_tests.rs"]
mod tests;
