//! One entry of the notifications in the side panel. One whose sender still
//! waits for an answer shows its buttons.

use std::time::Instant;

use niwoe_ui::{paint::Rect, Theme};
use tiny_skia::PixmapMut;

use super::{
    close_button, meta_line, relative_time, text_row, wrap_two, NoteHit, LINE, META, S, T, TITLE,
};
use crate::notification_parts as parts;
use crate::notifications::center::Entry;

/// The width of an entry's text beside its close button.
fn text_width(width: i32) -> i32 {
    width - 2 * T.entry_padding - T.close_size
}

fn body(entry: &Entry, width: i32) -> (String, String) {
    wrap_two(entry.notification.body.trim(), text_width(width), META)
}

/// The height of an entry `width` wide: sender, title, up to two lines of
/// text and its buttons while they are live.
pub(crate) fn height(entry: &Entry, width: i32) -> i32 {
    let (first, second) = body(entry, width);
    let lines = 2 + i32::from(!first.is_empty()) + i32::from(!second.is_empty());
    2 * T.entry_padding + lines * LINE + parts::actions_height(entry.live_actions())
}

/// Paint `entry` into `item`; `focus` is the button the keyboard is on.
pub(crate) fn paint(
    canvas: &mut PixmapMut<'_>,
    item: Rect,
    entry: &Entry,
    focus: Option<(u32, usize)>,
    now: Instant,
    theme: &Theme,
    hits: &mut Vec<(crate::Rect, NoteHit)>,
) {
    let p = theme.palette;
    let n = &entry.notification;
    let x = item.x + T.entry_padding;
    let width = text_width(item.width);
    let mut y = item.y + T.entry_padding;
    let ago = relative_time(n.created_at, now);
    meta_line(canvas, x, y, LINE, width, &n.app, &ago, theme);
    y += LINE;
    text_row(canvas, &n.title, x, y, LINE, width, TITLE, p.text);
    y += LINE;
    let (first, second) = body(entry, item.width);
    for line in [&first, &second] {
        if !line.is_empty() {
            text_row(canvas, line, x, y, LINE, width, META, p.text_dim);
            y += LINE;
        }
    }
    let close_x = item.x + item.width - S.xs - T.close_size;
    // On one line with the sender
    let close_y = item.y + T.entry_padding + (LINE - T.close_size) / 2;
    let close = close_button(canvas, close_x, close_y, theme);
    hits.push((close, NoteHit::Remove(n.id)));
    let actions = entry.live_actions();
    if !actions.is_empty() {
        let focused = focus.filter(|(id, _)| *id == n.id).map(|(_, i)| i);
        let row = item.width - 2 * T.entry_padding;
        parts::paint_actions(canvas, x, y, row, n.id, actions, focused, theme, hits);
    }
}
