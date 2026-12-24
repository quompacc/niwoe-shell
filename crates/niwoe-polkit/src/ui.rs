// The polkit password dialog, drawn with tiny-skia straight into the
// shared-memory buffer. Pure, no Wayland here.
//
// It speaks the lock card's language (`niwoe-scene`, approved draft "NIWOE
// Boot und Login"): a glass card with frame and the cards' soft shadow, a
// round accent cushion, the password pill with focus ring and button, one
// line of help or error below. A short title and a sentence say what is
// asked for (`wording.rs`); command and action are not shown (decision of
// the user, 21.12.2026: "only the password prompt"). Sizes in
// `niwoe_tokens::AuthDialog` and `LockScreen`, colours and radii from the
// active theme.
//
// Behind the glass lies the blurred wallpaper, never a window: niri looks
// through windows for the shell's cards (`xray`). Without blur the glass
// covers fully (`AuthDialog::cover_alpha`). So no window can dress up as
// part of the dialog.

use niwoe_config::ThemeConfig;
use niwoe_i18n::t;
use niwoe_scene::draw::{fill, line_height, rounded, stroke, symbol, text, with_alpha};
use niwoe_scene::{paint_line, paint_pill, FieldText, Style, Tone};
use niwoe_tokens::{AuthDialog, Elevation, LockScreen};
use niwoe_ui::{effect::Symbol, scale};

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
    /// The sentence below the title, wrapped once per request
    /// ([`message_lines`]).
    pub message: &'a [String],
    pub password_len: usize,
    pub status: Status,
    /// The compositor blurs what lies behind the glass.
    pub blurred: bool,
    pub hint: &'a str,
}

/// Room around the card for its shadow; the surface is this much larger
/// on every side.
pub const SHADOW_PAD: i32 = Elevation::CARD.outer_extent();

/// Width of the text column inside the card.
pub fn content_width() -> f32 {
    let d = AuthDialog::DEFAULT;
    (d.card_width - 2 * LockScreen::DEFAULT.card_padding) as f32
}

/// The message's paragraphs wrapped to the card, each cut with "…" after
/// `message_max_lines`. Done once per request, not per frame.
pub fn message_lines(paragraphs: &[impl AsRef<str>]) -> Vec<String> {
    let d = AuthDialog::DEFAULT;
    paragraphs
        .iter()
        .flat_map(|p| {
            wrap_text(
                d.message_size,
                p.as_ref(),
                content_width(),
                d.message_max_lines,
            )
        })
        .collect()
}

/// The title cut to the room beside the cushion. Once per request.
pub fn title_line(title: &str) -> String {
    let d = AuthDialog::DEFAULT;
    let t = LockScreen::DEFAULT;
    let room = content_width() - (t.avatar_size + t.avatar_gap) as f32;
    niwoe_ui::truncate_to_fit(title, room as i32, d.title_size)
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

/// Width and height of the card for this content.
pub fn card_size(message: usize) -> (u32, u32) {
    let d = AuthDialog::DEFAULT;
    let t = LockScreen::DEFAULT;
    let h = 2.0 * t.card_padding as f32
        + t.avatar_size as f32
        + d.block_gap as f32
        + message_height(message)
        + t.field_height as f32
        + t.field_line_gap as f32
        + line_height(t.line_size);
    (d.card_width as u32, h.ceil() as u32)
}

/// Width and height of the surface: the card and its shadow margin.
pub fn surface_size(message: usize) -> (u32, u32) {
    let (w, h) = card_size(message);
    let pad = 2 * SHADOW_PAD as u32;
    (w + pad, h + pad)
}

/// Render the dialog into `pixels` (logical `width`×`height` at the current
/// scale, BGRA premultiplied,
/// as `wl_shm` ARGB8888 wants it). Allocates nothing.
pub fn render(pixels: &mut [u8], width: u32, height: u32, theme: &ThemeConfig, view: &View<'_>) {
    let n = scale::canvas_bytes(width, height);
    let Some(buf) = pixels.get_mut(..n) else {
        return;
    };
    buf.fill(0);
    let style = Style::from_theme(theme);
    let p = style.palette;
    let d = AuthDialog::DEFAULT;
    let t = LockScreen::DEFAULT;
    let (cw, ch) = card_size(view.message.len());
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
    let Some(mut out) = scale::canvas(buf, width, height) else {
        return;
    };
    let out = &mut out;
    if let Some(glass) = rounded(cx, cy, cw, ch, style.card_radius) {
        fill(out, &glass, with_alpha(p.surface, d.cover(p, view.blurred)));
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

    // The password pill and the line below it.
    let field_h = t.field_height as f32;
    let field = if view.password_len == 0 && view.status != Status::Checking {
        FieldText::Placeholder(t!("Password"))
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
        Status::Checking => (t!("Checking …"), Tone::Dim),
        Status::Failed => (t!("Wrong password"), Tone::Error),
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
