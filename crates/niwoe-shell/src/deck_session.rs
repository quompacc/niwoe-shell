use super::*;
use niwoe_i18n::{mark, t};

/// The restart note when the marker gave no reason of its own.
pub(crate) const RESTART_NOTE: &str = mark!("A restart finishes an update.");

/// What the marker says about the restart, or the usual note.
pub(crate) fn restart_note(need: &crate::restart_required::RestartNeed) -> &str {
    need.reason
        .as_deref()
        .unwrap_or_else(|| niwoe_i18n::tr(RESTART_NOTE))
}

/// The menu's hit and slot for a session action of `SESSION_ACTIONS`.
pub(super) fn target(
    id: &str,
) -> Option<(QuickSettingsHit, &'static std::thread::LocalKey<Cell<Rect>>)> {
    Some(match id {
        "power-lock" => (QuickSettingsHit::Lock, &LOCK),
        "power-sleep" => (QuickSettingsHit::Sleep, &SLEEP),
        "power-logout" => (QuickSettingsHit::Logout, &LOGOUT),
        "power-restart" => (QuickSettingsHit::Restart, &RESTART),
        "power-off" => (QuickSettingsHit::PowerOff, &POWER_OFF),
        _ => return None,
    })
}

/// The first row ends the session or pauses the machine, the second stops
/// it: lock, sleep, log out; restart, power off. Each row splits the width
/// evenly. Sleep is left out when logind does not offer it.
fn row_of(id: &str) -> i32 {
    i32::from(matches!(id, "power-restart" | "power-off"))
}

/// t!("Confirm") on the action chosen once. Locking runs at once.
pub(super) fn tile_label<'a>(id: &str, label: &'a str, armed: Option<&str>) -> &'a str {
    if armed == Some(id) && id != "power-lock" {
        t!("Confirm")
    } else {
        label
    }
}

fn shown(id: &str, state: &QuickSettingsState<'_>) -> bool {
    id != "power-sleep" || state.can_suspend
}

/// Session tiles from `top` in `x .. x + w`, and below them the restart
/// note when a restart finishes an update. The label of an armed tile reads
/// t!("Confirm"); choosing it again runs the action.
/// The symbol's colour: power off warns in the error colour (approved
/// draft), a restart that finishes an update is in the accent, the rest
/// in the text colour.
pub(super) fn symbol_color(id: &str, marked: bool, ink: &Ink) -> niwoe_ui::style::Color {
    if marked {
        ink.accent
    } else if id == "power-off" {
        ink.error
    } else {
        ink.text
    }
}

pub(super) fn draw(
    pm: &mut PixmapMut<'_>,
    ink: &Ink,
    x: i32,
    top: i32,
    w: i32,
    state: &QuickSettingsState<'_>,
) {
    let q = QuickSettings::DEFAULT;
    for row in 0..q.session_rows {
        let in_row = || {
            crate::settings_view::SESSION_ACTIONS
                .iter()
                .filter(move |(id, _, _)| row_of(id) == row && shown(id, state))
        };
        let count = in_row().count() as i32;
        if count == 0 {
            continue;
        }
        let cell_w = (w - (count - 1) * q.tile_gap) / count;
        let y = top + row * (q.session_height + q.tile_gap);
        for (i, (id, label, symbol)) in in_row().enumerate() {
            let label = niwoe_i18n::tr(label);
            let Some((_, slot)) = target(id) else {
                continue;
            };
            let i = i as i32;
            let cell_x = x + i * (cell_w + q.tile_gap);
            // The last tile takes the rounding rest.
            let width = if i == count - 1 {
                x + w - cell_x
            } else {
                cell_w
            };
            let cell = rect(cell_x, y, width, q.session_height);
            let armed = tile_label(id, label, state.armed) != label;
            let marked = *id == "power-restart" && state.restart.is_some();
            tile(pm, ink, cell, armed);
            if marked {
                outline(pm, cell, ink.accent, TILE_RADIUS, BORDER);
            }
            let size = q.icon_size;
            let gap = q.icon_box_radius;
            let icon_y = cell.y + (cell.height - size - gap - q.label_height) / 2;
            draw_symbol(
                pm,
                *symbol,
                cell.x + (cell.width - size) / 2,
                icon_y,
                size,
                symbol_color(id, marked, ink),
            );
            let text = tile_label(id, label, state.armed);
            let room = cell.width - 2 * q.tile_padding;
            let text = truncate_to_fit(text, room, CAPTION);
            let label_x = cell.x + (cell.width - measure_text(&text, CAPTION).0) / 2;
            let label_rect = rect(cell.x, icon_y + size + gap, cell.width, q.label_height);
            text_at(pm, &text, label_x, label_rect, CAPTION, ink.text);
            slot.with(|slot| slot.set(hit(cell)));
        }
    }
    for (id, _, _) in &crate::settings_view::SESSION_ACTIONS {
        if !shown(id, state) {
            if let Some((_, slot)) = target(id) {
                slot.with(|slot| slot.set(ZERO_RECT));
            }
        }
    }
    if let Some(need) = state.restart {
        let note = truncate_to_fit(restart_note(need), w, CAPTION);
        let line = rect(x, top + q.session_block() + q.label_gap, w, q.label_height);
        text_at(pm, &note, x, line, CAPTION, ink.text);
    }
}
