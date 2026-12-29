//! The lock screen's and the login's picture (approved draft, round 5):
//! a large clock with the date, a glass card with the user, the password
//! pill, and glass pills
//! along the bottom edge. Maße in `niwoe_tokens::LockScreen`.

use niwoe_tokens::{contrast_text, Color, Elevation, Interaction, LockScreen};
use niwoe_ui::{effect::Symbol, scale};
use tiny_skia::{PathBuilder, Pixmap, PixmapMut, Rect};

use crate::draw::{
    capsule, fill, line_height, rounded, stroke, symbol, text, text_centered, with_alpha,
};
use crate::Style;

/// Where the parts sit on a `width`×`height` screen, all logical.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    pub clock_top: f32,
    pub date_top: f32,
    pub card: (i32, i32, i32, i32),
}

impl Layout {
    pub fn new(width: u32, height: u32) -> Layout {
        let t = LockScreen::DEFAULT;
        let stack = t.clock_size + t.clock_gap as f32 + t.date_size + t.card_gap as f32;
        let card_h = t.card_height();
        let free = (height as f32 - stack - card_h as f32).max(0.0);
        let clock_top = (free * t.top_share).round();
        let date_top = clock_top + t.clock_size + t.clock_gap as f32;
        let card_top = (date_top + t.date_size + t.card_gap as f32).round() as i32;
        let card_w = t.card_width.min(width as i32);
        let card_x = (width as i32 - card_w) / 2;
        Layout {
            clock_top,
            date_top,
            card: (card_x, card_top, card_w, card_h),
        }
    }

    /// The user row's avatar circle: left, top, diameter.
    pub fn avatar(&self) -> (f32, f32, f32) {
        let t = LockScreen::DEFAULT;
        let pad = t.card_padding as f32;
        let (cx, cy, _, _) = self.card;
        (cx as f32 + pad, cy as f32 + pad, t.avatar_size as f32)
    }

    /// The password pill: left, top, width, height.
    pub fn field(&self) -> (f32, f32, f32, f32) {
        let t = LockScreen::DEFAULT;
        let pad = t.card_padding as f32;
        let (cx, _, cw, _) = self.card;
        let (_, ay, avatar) = self.avatar();
        (
            cx as f32 + pad,
            ay + avatar + t.card_row_gap as f32,
            cw as f32 - 2.0 * pad,
            t.field_height as f32,
        )
    }

    /// The round accent button inside the pill: left, top, diameter.
    pub fn button(&self) -> (f32, f32, f32) {
        pill_button(self.field())
    }
}

/// The arrow in a password pill at `(x, y, w, h)`: left, top, diameter.
pub fn pill_button((fx, fy, fw, fh): (f32, f32, f32, f32)) -> (f32, f32, f32) {
    let t = LockScreen::DEFAULT;
    let button = t.button_size as f32;
    (
        fx + fw - t.button_inset as f32 - button,
        fy + (fh - button) / 2.0,
        button,
    )
}

/// Whether the point is on the round button.
pub fn on_button((bx, by, size): (f32, f32, f32), x: f64, y: f64) -> bool {
    let half = f64::from(size) / 2.0;
    let (dx, dy) = (x - f64::from(bx) - half, y - f64::from(by) - half);
    dx * dx + dy * dy <= half * half
}

/// Paint the background's card shadow once; the background stays as it is
/// afterwards, every picture starts from it.
pub fn bake_shadow(bg: &mut Pixmap, layout: &Layout, style: &Style) {
    let (x, y, w, h) = layout.card;
    let (bw, bh) = scale::logical_size(bg.width(), bg.height());
    let card = Elevation::CARD;
    niwoe_ui::draw_soft_shadow(
        bg.data_mut(),
        bw as i32,
        bh as i32,
        x,
        y,
        w,
        h,
        style.card_radius,
        card.blur,
        card.alpha(style.light),
        Elevation::grain(style.light),
        card.offset_y,
        true,
    );
}

/// The large clock and the date below it, centred.
pub fn paint_clock(out: &mut PixmapMut, style: &Style, layout: &Layout, time: &str, date: &str) {
    let t = LockScreen::DEFAULT;
    let p = &style.palette;
    let (width, _) = scale::logical_size(out.width(), out.height());
    let middle = width as f32 / 2.0;
    let drawn = crate::fonts::with_clock_face(|face| {
        crate::draw::clock_text(
            out,
            face,
            time,
            t.clock_size,
            t.clock_tracking,
            middle,
            layout.clock_top,
            p.text,
        );
    });
    if drawn.is_none() {
        text_centered(out, time, t.clock_size, middle, layout.clock_top, p.text);
    }
    text_centered(out, date, t.date_size, middle, layout.date_top, p.text);
}

/// What the password pill shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldText<'a> {
    /// Nothing typed yet: the prompt, dimmed.
    Placeholder(&'a str),
    /// A secret answer: this many dots.
    Dots(usize),
    /// An answer the prompt allows to be seen.
    Visible(&'a str),
}

/// How a message speaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Dim,
    Warning,
    Error,
}

/// The glass card's content.
#[derive(Debug, Clone, Copy)]
pub struct Card<'a> {
    pub user: &'a str,
    pub field: FieldText<'a>,
    /// The pill's frame turns into the error colour, its focus ring goes.
    pub failed: bool,
    /// A message below the name; mostly empty.
    pub line: &'a str,
    pub tone: Tone,
}

/// The glass card at `layout.card`: avatar with the initial, name and the
/// password pill. A message stands below the name; one that is too long for
/// it (PAM may say anything) below the card. `cover` is the card's
/// tint cover for this background.
pub fn paint_card(out: &mut PixmapMut, style: &Style, layout: &Layout, card: &Card, cover: u8) {
    let t = LockScreen::DEFAULT;
    let p = &style.palette;
    let (cx, cy, cw, ch) = layout.card;
    let (cx, cy, cw, ch) = (cx as f32, cy as f32, cw as f32, ch as f32);
    if let Some(glass) = rounded(cx, cy, cw, ch, style.card_radius) {
        fill(out, &glass, with_alpha(p.surface, cover));
        stroke(out, &glass, style.frame, 1.0);
    }

    // The user: avatar with the initial, name, subline.
    let (ax, ay, avatar) = layout.avatar();
    if let Some(circle) = capsule(ax, ay, avatar, avatar) {
        fill(out, &circle, with_alpha(p.accent, t.accent_alpha));
    }
    let initial: String = card
        .user
        .chars()
        .take(1)
        .flat_map(char::to_uppercase)
        .collect();
    text_centered(
        out,
        &initial,
        t.initial_size,
        ax + avatar / 2.0,
        ay + (avatar - line_height(t.initial_size)) / 2.0,
        p.accent,
    );
    let name_x = ax + avatar + t.avatar_gap as f32;
    // The login's button to change the user stands at the end of the row.
    let room = cx + cw - (t.card_padding + t.button_size) as f32 - name_x;
    let below = !card.line.is_empty() && line_width(card.line, card.tone) > room;
    let line = if below { "" } else { card.line };
    let mut lines = line_height(t.name_size);
    if !line.is_empty() {
        lines += t.name_line_gap as f32 + line_height(t.line_size);
    }
    let name_top = ay + (avatar - lines) / 2.0;
    text(out, card.user, t.name_size, name_x, name_top, p.text);
    let line_top = name_top + line_height(t.name_size) + t.name_line_gap as f32;
    paint_line(out, style, name_x, line_top, line, card.tone);
    if below {
        let top = cy + ch + t.card_row_gap as f32;
        text_centered(out, card.line, t.line_size, cx + cw / 2.0, top, p.text);
    }

    paint_pill(out, style, layout.field(), card.field, card.failed);
}

/// The password pill at `(x, y, w, h)`: frame (the error colour when
/// `failed`), the accent focus ring otherwise, the lock, the prompt or the
/// dots, and the round accent button at its end. Shared by the lock card,
/// the login and the polkit dialog.
pub fn paint_pill(
    out: &mut PixmapMut,
    style: &Style,
    (fx, fy, fw, field_h): (f32, f32, f32, f32),
    field: FieldText,
    failed: bool,
) {
    let t = LockScreen::DEFAULT;
    let p = &style.palette;
    if let Some(pill) = rounded(fx, fy, fw, field_h, field_h / 2.0) {
        fill(out, &pill, with_alpha(p.text, t.fill_alpha));
        stroke(out, &pill, if failed { p.error } else { style.frame }, 1.0);
    }
    if !failed {
        let o = t.ring_offset + t.ring_width / 2.0;
        if let Some(ring) = rounded(
            fx - o,
            fy - o,
            fw + 2.0 * o,
            field_h + 2.0 * o,
            field_h / 2.0 + o,
        ) {
            stroke(out, &ring, p.accent, t.ring_width);
        }
    }
    let icon_x = fx + t.field_padding as f32;
    symbol(
        out,
        Symbol::Lock,
        p.text_dim,
        t.field_icon_size,
        icon_x,
        fy + field_h / 2.0,
    );
    let content_x = icon_x + t.field_icon_size as f32 + t.field_icon_gap as f32;
    let text_top = fy + (field_h - line_height(t.field_text_size)) / 2.0;
    match field {
        FieldText::Placeholder(prompt) => {
            text(
                out,
                prompt,
                t.field_text_size,
                content_x,
                text_top,
                p.text_dim,
            );
        }
        FieldText::Visible(answer) => {
            text(out, answer, t.field_text_size, content_x, text_top, p.text);
        }
        FieldText::Dots(len) => {
            let step = t.dot_size + t.dot_gap;
            for i in 0..len.min(t.dot_max) {
                let x = content_x + i as f32 * step;
                let y = fy + (field_h - t.dot_size) / 2.0;
                if let Some(dot) = capsule(x, y, t.dot_size, t.dot_size) {
                    fill(out, &dot, p.text);
                }
            }
        }
    }
    let (bx, by, button) = pill_button((fx, fy, fw, field_h));
    if let Some(ground) = rounded(bx, by, button, button, button / 2.0) {
        fill(out, &ground, p.accent);
    }
    symbol(
        out,
        Symbol::ArrowRight,
        contrast_text(p.accent),
        t.button_icon_size,
        bx + (button - t.button_icon_size as f32) / 2.0,
        by + button / 2.0,
    );
}

fn line_width(line: &str, tone: Tone) -> f32 {
    let t = LockScreen::DEFAULT;
    let sign = match tone {
        Tone::Dim => 0,
        _ => t.line_icon_size as i32 + t.line_icon_gap,
    };
    (sign + niwoe_ui::measure_text(line, t.line_size).0) as f32
}

/// A message starting at `(x, top)`; warning and error get the warning sign
/// in front. Nothing for an empty one.
pub fn paint_line(out: &mut PixmapMut, style: &Style, x: f32, top: f32, line: &str, tone: Tone) {
    if line.is_empty() {
        return;
    }
    let t = LockScreen::DEFAULT;
    let p = &style.palette;
    let color = match tone {
        Tone::Dim => p.text_dim,
        Tone::Warning => p.warning,
        Tone::Error => p.error,
    };
    let mut line_x = x;
    if tone != Tone::Dim {
        let size = t.line_icon_size;
        let middle = top + line_height(t.line_size) / 2.0;
        symbol(out, Symbol::Warning, color, size, line_x, middle);
        line_x += size as f32 + t.line_icon_gap as f32;
    }
    text(out, line, t.line_size, line_x, top, color);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// How a footer pill shows itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PillState {
    Rest,
    /// Under the pointer: the glass gets more opaque, like in the Hub.
    Hover,
    /// Chosen once, waiting for the second choice that confirms it: on
    /// the accent.
    Armed,
}

/// A glass pill along the bottom edge with symbol and label parts and a
/// thin line between two parts.
#[derive(Debug, Clone, Copy)]
pub struct FooterPill<'a> {
    pub side: Side,
    /// Distance from the footer margin towards the middle, for a second
    /// pill beside the first.
    pub inset: f32,
    pub parts: &'a [(Symbol, &'a str)],
    pub state: PillState,
}

impl FooterPill<'_> {
    pub fn width(&self) -> f32 {
        let t = LockScreen::DEFAULT;
        let pad = t.pill_padding as f32;
        let parts_width: f32 = self.parts.iter().map(|(_, label)| part_width(label)).sum();
        // Each line between two parts has one padding on either side.
        2.0 * pad + parts_width + self.parts.len().saturating_sub(1) as f32 * (2.0 * pad + 1.0)
    }

    /// Left, top, width, height on a `width`×`height` screen.
    pub fn rect(&self, width: u32, height: u32) -> (f32, f32, f32, f32) {
        let t = LockScreen::DEFAULT;
        let h = t.pill_height as f32;
        let w = self.width();
        let x = match self.side {
            Side::Left => t.footer_margin as f32 + self.inset,
            Side::Right => width as f32 - t.footer_margin as f32 - self.inset - w,
        };
        (x, height as f32 - t.footer_bottom as f32 - h, w, h)
    }
}

fn part_width(label: &str) -> f32 {
    let t = LockScreen::DEFAULT;
    t.line_icon_size as f32
        + t.line_icon_gap as f32
        + niwoe_ui::measure_text(label, t.line_size).0 as f32
}

/// Draw `pill`; `cover` is the glass tint cover for this background.
pub fn paint_footer_pill(out: &mut PixmapMut, style: &Style, pill: &FooterPill, cover: u8) {
    let t = LockScreen::DEFAULT;
    let p = &style.palette;
    let (width, height) = scale::logical_size(out.width(), out.height());
    let (x, y, w, h) = pill.rect(width, height);
    let icon = t.line_icon_size as f32;
    let pad = t.pill_padding as f32;
    let ink = match pill.state {
        PillState::Armed => contrast_text(p.accent),
        _ => p.text,
    };
    if let Some(shape) = rounded(x, y, w, h, h / 2.0) {
        match pill.state {
            PillState::Armed => fill(out, &shape, p.accent),
            PillState::Rest | PillState::Hover => {
                fill(out, &shape, with_alpha(p.surface, cover));
                if pill.state == PillState::Hover {
                    fill(
                        out,
                        &shape,
                        with_alpha(p.text, Interaction::GLASS_HOVER_ALPHA),
                    );
                }
                stroke(out, &shape, style.frame, 1.0);
            }
        }
    }
    let mut part_x = x + pad;
    for (index, (glyph, label)) in pill.parts.iter().enumerate() {
        if index > 0 {
            let line_x = part_x + pad;
            if let Some(rect) = Rect::from_xywh(line_x, y + (h - icon) / 2.0, 1.0, icon) {
                // The bar's hairline: the text colour, faint.
                let line = with_alpha(ink, niwoe_tokens::Panel::DEFAULT.divider_alpha);
                fill(out, &PathBuilder::from_rect(rect), line);
            }
            part_x = line_x + 1.0 + pad;
        }
        symbol(out, *glyph, ink, t.line_icon_size, part_x, y + h / 2.0);
        text(
            out,
            label,
            t.line_size,
            part_x + icon + t.line_icon_gap as f32,
            y + (h - line_height(t.line_size)) / 2.0,
            ink,
        );
        part_x += part_width(label);
    }
}

/// `color` over every pixel of `out`, for a plain start.
pub fn clear(out: &mut PixmapMut, color: Color) {
    out.fill(tiny_skia::Color::from_rgba8(
        color.r, color.g, color.b, color.a,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stack_is_centred_a_little_high() {
        let layout = Layout::new(1280, 800);
        let (x, y, w, h) = layout.card;
        assert_eq!(x + w / 2, 640);
        assert!(layout.clock_top > 100.0 && layout.clock_top < 200.0);
        assert!(y + h < 800 - LockScreen::DEFAULT.pill_height);
        // A tiny screen squeezes the free space, never below zero.
        assert_eq!(Layout::new(400, 300).clock_top, 0.0);
    }

    #[test]
    fn the_parts_of_the_card_nest() {
        let layout = Layout::new(1366, 768);
        let (cx, cy, cw, ch) = layout.card;
        let (fx, fy, fw, fh) = layout.field();
        let (bx, by, b) = layout.button();
        assert!(fx > cx as f32 && fx + fw < (cx + cw) as f32);
        assert!(fy > cy as f32 && fy + fh < (cy + ch) as f32);
        assert!(bx > fx && bx + b < fx + fw && by > fy && by + b < fy + fh);
    }

    #[test]
    fn a_second_pill_sits_beside_the_first() {
        let parts = [(Symbol::Refresh, "Neustart")];
        let first = FooterPill {
            side: Side::Right,
            inset: 0.0,
            parts: &parts,
            state: PillState::Rest,
        };
        let (x1, y1, w1, _) = first.rect(1280, 720);
        let second = FooterPill {
            inset: w1 + 8.0,
            ..first
        };
        let (x2, y2, w2, _) = second.rect(1280, 720);
        assert_eq!(y1, y2);
        assert_eq!(x2 + w2 + 8.0, x1);
    }
}
