//! Toasts and the notification history, painted onto the notification
//! surface below the bar's right island (approved draft, round 3).
//!
//! The surface is as wide as a card and tall enough for the history; only
//! the cards are painted, blurred and take input.

use std::time::Instant;

use niwoe_config::{ThemeConfig, ThemeSurface};
use niwoe_tokens::{Notifications as Tokens, Spacing, Typography};
use niwoe_ui::{
    effect::{measure_text, paint_fill, paint_text, rounded_rect_path, truncate_to_fit},
    paint::Rect,
    style::Color,
    Theme,
};
use tiny_skia::{PixmapMut, PixmapPaint, Transform};

use crate::notifications::{center, Notification, NotificationCenter};
use crate::panel_view::status_symbols::{icon, Symbol};

const T: Tokens = Tokens::DEFAULT;
const S: Spacing = Spacing::DEFAULT;
const META: f32 = Typography::DEFAULT.caption_size as f32;
const TITLE: f32 = Typography::DEFAULT.body_size as f32;
const LINE: i32 = Typography::DEFAULT.body_size as i32 + S.xs;
const HEADER: i32 = T.close_size;

/// Where a click on the notification surface lands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NoteHit {
    /// The body of a toast: open the history.
    Open,
    Dismiss(u32),
    Remove(u32),
    ToggleDnd,
    ClearAll,
    /// Inside a card, on nothing that acts.
    Card,
}

/// The cards painted, for the blur and the input region.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Cards {
    pub rects: [crate::Rect; 1 + T.max_compact],
    pub len: usize,
}

impl Default for Cards {
    fn default() -> Self {
        let none = crate::Rect {
            x: 0,
            y: 0,
            w: 0,
            h: 0,
        };
        Self {
            rects: [none; 1 + T.max_compact],
            len: 0,
        }
    }
}

impl Cards {
    pub fn iter(&self) -> impl Iterator<Item = &crate::Rect> + Clone {
        self.rects[..self.len].iter()
    }

    fn push(&mut self, rect: Rect) {
        if let Some(slot) = self.rects.get_mut(self.len) {
            *slot = shell_rect(rect);
            self.len += 1;
        }
    }
}

fn shell_rect(r: Rect) -> crate::Rect {
    crate::Rect {
        x: r.x,
        y: r.y,
        w: r.width,
        h: r.height,
    }
}

/// Paint the toasts (or, with `history`, the history card) and collect the
/// click targets into `hits`.
pub(crate) fn draw(
    canvas: &mut PixmapMut<'_>,
    center: &NotificationCenter,
    history: bool,
    now: Instant,
    config: &ThemeConfig,
    hits: &mut Vec<(crate::Rect, NoteHit)>,
) -> Cards {
    hits.clear();
    let theme = crate::ui::tokens::glass_theme_from_config(config);
    let mut cards = Cards::default();
    if history {
        draw_history(canvas, center, now, config, &theme, hits, &mut cards);
        return cards;
    }
    let mut y = 0;
    for (index, notification) in center.toasts().take(1 + T.max_compact).enumerate() {
        let height = if index == 0 {
            toast_height(notification)
        } else {
            T.compact_height
        };
        let area = Rect {
            x: 0,
            y,
            width: T.width,
            height,
        };
        if area.y + area.height > T.surface_height() {
            break;
        }
        crate::glass_card::paint_glass(canvas, area, T.card_radius, config, ThemeSurface::Popup);
        hits.push((shell_rect(area), NoteHit::Open));
        if index == 0 {
            paint_toast(canvas, area, notification, now, &theme, hits);
        } else {
            paint_compact(canvas, area, notification, &theme, hits);
        }
        cards.push(area);
        y += height + T.row_gap;
    }
    cards
}

/// A full toast: header with sender and close button, title, up to two
/// lines of body, the remaining-time bar for toasts that expire.
fn toast_height(n: &Notification) -> i32 {
    let body = if n.body.trim().is_empty() {
        0
    } else {
        2 * LINE
    };
    let bar = if n.expires_in.is_some() {
        T.row_gap + T.progress_height
    } else {
        0
    };
    2 * T.card_padding + HEADER + LINE + body + bar
}

fn paint_toast(
    canvas: &mut PixmapMut<'_>,
    area: Rect,
    n: &Notification,
    now: Instant,
    theme: &Theme,
    hits: &mut Vec<(crate::Rect, NoteHit)>,
) {
    let p = theme.palette;
    let x = area.x + T.card_padding;
    let width = area.width - 2 * T.card_padding;
    let mut y = area.y + T.card_padding;
    meta_line(
        canvas,
        x,
        y,
        HEADER,
        width - T.close_size,
        &n.app,
        "jetzt",
        theme,
    );
    let close = close_button(
        canvas,
        area.x + area.width - T.card_padding / 2 - T.close_size,
        y,
        theme,
    );
    hits.push((close, NoteHit::Dismiss(n.id)));
    y += HEADER;
    text_row(canvas, &n.title, x, y, LINE, width, TITLE, p.text);
    y += LINE;
    if !n.body.trim().is_empty() {
        let (first, second) = wrap_two(n.body.trim(), width, META);
        text_row(canvas, &first, x, y, LINE, width, META, p.text_dim);
        text_row(canvas, &second, x, y + LINE, LINE, width, META, p.text_dim);
        y += 2 * LINE;
    }
    if let Some(left) = center::remaining(n, now) {
        let track = Rect {
            x,
            y: y + T.row_gap,
            width,
            height: T.progress_height,
        };
        let dim = p.text_dim;
        fill(
            canvas,
            track,
            Color::rgba(dim.r, dim.g, dim.b, T.entry_fill_alpha * 2),
        );
        let done = Rect {
            width: (width as f32 * left).round() as i32,
            ..track
        };
        fill(canvas, done, dim);
    }
}

/// An older toast: title and a line of body.
fn paint_compact(
    canvas: &mut PixmapMut<'_>,
    area: Rect,
    n: &Notification,
    theme: &Theme,
    hits: &mut Vec<(crate::Rect, NoteHit)>,
) {
    let p = theme.palette;
    let x = area.x + T.card_padding;
    let width = area.width - 2 * T.card_padding - T.close_size;
    let top = area.y + (area.height - 2 * LINE) / 2;
    text_row(canvas, &n.title, x, top, LINE, width, TITLE, p.text);
    let second = if n.body.trim().is_empty() {
        &n.app
    } else {
        &n.body
    };
    text_row(
        canvas,
        second.trim(),
        x,
        top + LINE,
        LINE,
        width,
        META,
        p.text_dim,
    );
    let cy = area.y + (area.height - T.close_size) / 2;
    let close = close_button(
        canvas,
        area.x + area.width - T.card_padding / 2 - T.close_size,
        cy,
        theme,
    );
    hits.push((close, NoteHit::Dismiss(n.id)));
}

fn draw_history(
    canvas: &mut PixmapMut<'_>,
    center: &NotificationCenter,
    now: Instant,
    config: &ThemeConfig,
    theme: &Theme,
    hits: &mut Vec<(crate::Rect, NoteHit)>,
    cards: &mut Cards,
) {
    let p = theme.palette;
    let pad = T.history_padding;
    let count = center.history().count() as i32;
    let fixed = 2 * pad + HEADER + T.row_gap + T.dnd_row_height + T.row_gap;
    let room = (T.history_max_height - fixed).max(0);
    let entry_stride = T.entry_height + T.row_gap / 2;
    let shown = (room / entry_stride).min(count);
    let list_h = if count == 0 {
        LINE * 2
    } else {
        shown * entry_stride
    };
    let area = Rect {
        x: 0,
        y: 0,
        width: T.width,
        height: fixed + list_h,
    };
    crate::glass_card::paint_glass(canvas, area, T.card_radius, config, ThemeSurface::Popup);
    hits.push((shell_rect(area), NoteHit::Card));
    cards.push(area);

    let x = pad;
    let width = area.width - 2 * pad;
    let mut y = pad;
    text_row(
        canvas,
        "Benachrichtigungen",
        x,
        y,
        HEADER,
        width,
        TITLE,
        p.text,
    );
    if count > 0 {
        let label = "Alle löschen";
        let label_w = measure_text(label, META).0;
        let button = Rect {
            x: x + width - label_w - 2 * S.sm,
            y,
            width: label_w + 2 * S.sm,
            height: HEADER,
        };
        text_row(
            canvas,
            label,
            button.x + S.sm,
            y,
            HEADER,
            label_w,
            META,
            p.accent,
        );
        hits.push((shell_rect(button), NoteHit::ClearAll));
    }
    y += HEADER + T.row_gap;

    // "Nicht stören" row with its switch; the whole row toggles.
    let row = Rect {
        x,
        y,
        width,
        height: T.dnd_row_height,
    };
    let alt = p.text;
    fill(
        canvas,
        row,
        Color::rgba(alt.r, alt.g, alt.b, T.entry_fill_alpha),
    );
    symbol(
        canvas,
        Symbol::Bell(true),
        row.x + S.md,
        row.y,
        row.height,
        p.text_dim,
    );
    let label_x = row.x + S.md + niwoe_tokens::Panel::DEFAULT.status_icon_size + S.sm;
    text_row(
        canvas,
        "Nicht stören",
        label_x,
        y,
        row.height,
        width,
        META,
        p.text,
    );
    switch(canvas, row, center.dnd(), theme);
    hits.push((shell_rect(row), NoteHit::ToggleDnd));
    y += row.height + T.row_gap;

    if count == 0 {
        let text = "Keine Benachrichtigungen";
        let tx = x + (width - measure_text(text, META).0) / 2;
        text_row(canvas, text, tx, y, list_h, width, META, p.text_dim);
        return;
    }
    for entry in center.history().take(shown as usize) {
        let item = Rect {
            x,
            y,
            width,
            height: T.entry_height,
        };
        if entry.unread {
            if let Some(path) = rounded_rect_path(item, T.entry_radius) {
                paint_fill(
                    canvas,
                    &path,
                    Color::rgba(alt.r, alt.g, alt.b, T.entry_fill_alpha),
                );
            }
        }
        let n = &entry.notification;
        let ix = item.x + T.entry_padding;
        let iw = item.width - 2 * T.entry_padding - T.close_size;
        let top = item.y + (item.height - 3 * LINE) / 2;
        let ago = relative_time(n.created_at, now);
        meta_line(canvas, ix, top, LINE, iw, &n.app, &ago, theme);
        text_row(canvas, &n.title, ix, top + LINE, LINE, iw, TITLE, p.text);
        text_row(
            canvas,
            n.body.trim(),
            ix,
            top + 2 * LINE,
            LINE,
            iw,
            META,
            p.text_dim,
        );
        let cy = item.y + (item.height - T.close_size) / 2;
        let close = close_button(canvas, item.x + item.width - S.xs - T.close_size, cy, theme);
        hits.push((close, NoteHit::Remove(n.id)));
        y += entry_stride;
    }
}

/// "app · when": the sender in the text colour, the time dimmed.
#[allow(clippy::too_many_arguments)]
fn meta_line(
    canvas: &mut PixmapMut<'_>,
    x: i32,
    y: i32,
    height: i32,
    width: i32,
    app: &str,
    when: &str,
    theme: &Theme,
) {
    let app = if app.trim().is_empty() {
        "System"
    } else {
        app.trim()
    };
    let suffix = format!(" · {when}");
    let suffix_w = measure_text(&suffix, META).0;
    let app = truncate_to_fit(app, width - suffix_w, META);
    let app_w = measure_text(&app, META).0;
    text_row(canvas, &app, x, y, height, width, META, theme.palette.text);
    text_row(
        canvas,
        &suffix,
        x + app_w,
        y,
        height,
        suffix_w,
        META,
        theme.palette.text_dim,
    );
}

/// One line of text, vertically centred in `height`, cut to `width`.
#[allow(clippy::too_many_arguments)]
fn text_row(
    canvas: &mut PixmapMut<'_>,
    text: &str,
    x: i32,
    y: i32,
    height: i32,
    width: i32,
    size: f32,
    color: Color,
) {
    if text.is_empty() || width <= 0 {
        return;
    }
    let text = truncate_to_fit(text, width, size);
    let (_, text_h) = measure_text(&text, size);
    paint_text(canvas, &text, x, y + (height + text_h) / 2, size, color);
}

/// Longest text the two-line wrap will look at.
const WRAP_MAX_CHARS: usize = 512;

/// Split `text` into two lines at word boundaries; the second is cut.
fn wrap_two(text: &str, width: i32, size: f32) -> (String, String) {
    // Intake already bounds the body; this keeps the measuring work bounded
    // regardless of the caller.
    let text = match text.char_indices().nth(WRAP_MAX_CHARS) {
        Some((end, _)) => &text[..end],
        None => text,
    };
    if measure_text(text, size).0 <= width {
        return (text.to_owned(), String::new());
    }
    let mut split = 0;
    for (index, ch) in text.char_indices() {
        if ch.is_whitespace() {
            if measure_text(&text[..index], size).0 > width {
                break;
            }
            split = index;
        }
    }
    if split == 0 {
        return (truncate_to_fit(text, width, size), String::new());
    }
    (
        text[..split].to_owned(),
        truncate_to_fit(text[split..].trim_start(), width, size),
    )
}

fn relative_time(at: Instant, now: Instant) -> String {
    let minutes = now.saturating_duration_since(at).as_secs() / 60;
    match minutes {
        0 => "jetzt".to_owned(),
        1..=59 => format!("vor {minutes} Min."),
        60..=1439 => format!("vor {} Std.", minutes / 60),
        _ => format!("vor {} Tg.", minutes / 1440),
    }
}

fn fill(canvas: &mut PixmapMut<'_>, rect: Rect, color: Color) {
    if rect.width <= 0 {
        return;
    }
    if let Some(path) = rounded_rect_path(rect, rect.height / 2) {
        paint_fill(canvas, &path, color);
    }
}

fn symbol(canvas: &mut PixmapMut<'_>, s: Symbol, x: i32, y: i32, height: i32, color: Color) {
    if let Some(pm) = icon(s, color) {
        let top = y + (height - pm.height() as i32) / 2;
        canvas.draw_pixmap(
            x,
            top,
            pm.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }
}

/// A round close button; returns its rectangle as a click target.
fn close_button(canvas: &mut PixmapMut<'_>, x: i32, y: i32, theme: &Theme) -> crate::Rect {
    let size = T.close_size;
    let icon_size = niwoe_tokens::Panel::DEFAULT.status_icon_size;
    symbol(
        canvas,
        Symbol::Close,
        x + (size - icon_size) / 2,
        y,
        size,
        theme.palette.text_dim,
    );
    crate::Rect {
        x,
        y,
        w: size,
        h: size,
    }
}

/// The "Nicht stören" switch at the end of `row`.
fn switch(canvas: &mut PixmapMut<'_>, row: Rect, on: bool, theme: &Theme) {
    let p = theme.palette;
    let track = Rect {
        x: row.x + row.width - S.md - T.switch_width,
        y: row.y + (row.height - T.switch_height) / 2,
        width: T.switch_width,
        height: T.switch_height,
    };
    let text = p.text;
    let (track_color, knob_color) = if on {
        (p.accent, niwoe_tokens::contrast_text(p.accent))
    } else {
        (
            Color::rgba(
                text.r,
                text.g,
                text.b,
                niwoe_tokens::Panel::DEFAULT.divider_alpha,
            ),
            text,
        )
    };
    fill(canvas, track, track_color);
    // The knob sits a few pixels inside the track (20 in 26).
    let inset = (T.switch_height - S.xl + S.xs) / 2;
    let knob_size = T.switch_height - 2 * inset;
    let knob = Rect {
        x: if on {
            track.x + track.width - inset - knob_size
        } else {
            track.x + inset
        },
        y: track.y + inset,
        width: knob_size,
        height: knob_size,
    };
    fill(canvas, knob, knob_color);
}

/// The click target under a surface-local point; the topmost wins.
pub(crate) fn hit(hits: &[(crate::Rect, NoteHit)], x: f64, y: f64) -> Option<NoteHit> {
    hits.iter()
        .rev()
        .find(|(r, _)| {
            x >= f64::from(r.x)
                && y >= f64::from(r.y)
                && x < f64::from(r.x + r.w)
                && y < f64::from(r.y + r.h)
        })
        .map(|(_, hit)| *hit)
}

#[cfg(test)]
#[path = "notification_view_tests.rs"]
mod tests;
