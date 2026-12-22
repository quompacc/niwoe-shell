//! The history behind the bell: t!("Do not disturb"), t!("Clear all") and the
//! entries, newest first. An entry whose sender still waits for an answer
//! shows its buttons; the keyboard walks them with Tab.

use niwoe_i18n::t;
use std::time::Instant;

use niwoe_config::{ThemeConfig, ThemeSurface};
use niwoe_ui::{
    effect::{measure_text, paint_fill, rounded_rect_path},
    paint::Rect,
    style::Color,
    Theme,
};
use tiny_skia::PixmapMut;

use super::{
    close_button, fill, meta_line, relative_time, shell_rect, switch, symbol, text_row, Cards,
    NoteHit, HEADER, LINE, META, S, T, TITLE,
};
use crate::notification_parts as parts;
use crate::notifications::{center::Entry, NotificationCenter};
use crate::panel_view::status_symbols::Symbol;

/// Height of an entry: three lines, and its buttons while they are live.
fn entry_height(entry: &Entry) -> i32 {
    T.entry_height + parts::actions_height(entry.live_actions())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    canvas: &mut PixmapMut<'_>,
    center: &NotificationCenter,
    focus: Option<(u32, usize)>,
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
    // As many entries as fit, each with its own height.
    let gap = T.row_gap / 2;
    let mut shown = 0;
    let mut list_h = 0;
    for entry in center.history() {
        let next = entry_height(entry) + gap;
        if list_h + next > room {
            break;
        }
        list_h += next;
        shown += 1;
    }
    if count == 0 {
        list_h = LINE * 2;
    }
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
        t!("Notifications"),
        x,
        y,
        HEADER,
        width,
        TITLE,
        p.text,
    );
    if count > 0 {
        let label = t!("Clear all");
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

    // t!("Do not disturb") row with its switch; the whole row toggles.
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
        t!("Do not disturb"),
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
        let text = t!("No notifications");
        let tx = x + (width - measure_text(text, META).0) / 2;
        text_row(canvas, text, tx, y, list_h, width, META, p.text_dim);
        return;
    }
    for entry in center.history().take(shown) {
        let item = Rect {
            x,
            y,
            width,
            height: entry_height(entry),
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
        let top = item.y + (T.entry_height - 3 * LINE) / 2;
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
        let cy = item.y + (T.entry_height - T.close_size) / 2;
        let close = close_button(canvas, item.x + item.width - S.xs - T.close_size, cy, theme);
        hits.push((close, NoteHit::Remove(n.id)));
        let actions = entry.live_actions();
        if !actions.is_empty() {
            let row_y = top + 3 * LINE;
            let focused = focus.filter(|(id, _)| *id == n.id).map(|(_, i)| i);
            let row_w = item.width - 2 * T.entry_padding;
            parts::paint_actions(
                canvas, ix, row_y, row_w, n.id, actions, focused, theme, hits,
            );
        }
        y += item.height + gap;
    }
}
