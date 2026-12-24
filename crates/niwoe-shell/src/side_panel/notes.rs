//! The notifications in the rest of the panel, newest first. What does not
//! fit is reached with the wheel, one entry at a time.

use niwoe_i18n::t;
use niwoe_ui::{effect::measure_text, paint::Rect as UiRect};

use super::{PanelHit, PanelUi, Pen, View, P};
use crate::{
    card_parts::{heading, rect, CAPTION},
    glass_kit::{fill, text_at},
    notification_view::{entry, NoteHit},
};

pub(super) fn draw(pen: &mut Pen<'_, '_>, area: UiRect, view: &View<'_>, ui: &mut PanelUi) {
    let q = niwoe_tokens::QuickSettings::DEFAULT;
    let (x, w) = (area.x, area.width);
    let count = view.center.history().count();
    let clear = t!("Clear all");
    let detail = (count > 0).then_some((clear, pen.ink.accent));
    if count > 0 {
        let width = measure_text(clear, CAPTION).0 + 2 * P.gap;
        let button = rect(
            x + w - width + P.gap,
            area.y - P.gap,
            width,
            q.label_height + 2 * P.gap,
        );
        if ui.hovered(PanelHit::ClearNotes) {
            fill(pen.pm, button, pen.ink.fill, q.icon_box_radius);
        }
        ui.push(button, PanelHit::ClearNotes);
    }
    let top = heading(
        pen.pm,
        &pen.ink,
        (x, area.y, w),
        t!("Notifications"),
        detail,
    );
    let list = rect(x, top, w, area.y + area.height - top);
    if count == 0 {
        ui.first_note = 0;
        let text = t!("No notifications");
        let line = rect(x, list.y, w, P.row_height.min(list.height));
        let text_x = x + (w - measure_text(text, CAPTION).0) / 2;
        if list.height > q.label_height {
            text_at(pen.pm, text, text_x, line, CAPTION, pen.ink.dim);
        }
        return;
    }

    // Not further than until the oldest is shown: how many fit from there?
    let height = |index: usize| {
        let entry = view.center.history().nth(index);
        entry.map_or(0, |entry| entry::height(entry, w)) + P.gap
    };
    let mut fit = 0;
    let mut used = 0;
    while fit < count {
        used += height(count - 1 - fit);
        if used - P.gap > list.height {
            break;
        }
        fit += 1;
    }
    ui.first_note = ui.first_note.min(count - fit.max(1));

    // A line at the end says how many more there are.
    let foot = q.label_height + P.gap;
    let all = ui.first_note + fit >= count;
    let room = list.height - if all { 0 } else { foot };
    let focused = match ui.focus {
        Some(PanelHit::Note(NoteHit::Action(id, index))) => Some((id, usize::from(index))),
        _ => None,
    };
    let mut y = list.y;
    let mut shown = 0;
    let entries = view.center.history().skip(ui.first_note);
    for entry in entries {
        let height = entry::height(entry, w);
        if y + height > list.y + room {
            break;
        }
        let item = rect(x, y, w, height);
        fill(
            pen.pm,
            item,
            pen.ink.fill,
            niwoe_tokens::Notifications::DEFAULT.entry_radius,
        );
        entry::paint(
            pen.pm,
            item,
            entry,
            focused,
            view.now,
            &pen.theme,
            &mut ui.note_hits,
        );
        for index in 0..ui.note_hits.len() {
            let (area, note) = ui.note_hits[index];
            ui.hits.push((area, PanelHit::Note(note)));
        }
        ui.note_hits.clear();
        y += height + P.gap;
        shown += 1;
    }
    let below = count - ui.first_note - shown;
    ui.more_notes = below > 0;
    if below > 0 && list.height >= foot {
        let text = t!("{count} more", count = below);
        let line = rect(x, list.y + list.height - q.label_height, w, q.label_height);
        let text_x = x + (w - measure_text(&text, CAPTION).0) / 2;
        text_at(pen.pm, &text, text_x, line, CAPTION, pen.ink.dim);
    }
}
