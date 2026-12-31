//! The session menu of the floating bar's power button: lock, sleep, log
//! out; restart, power off. The taskbar's start menu has the same actions.

use std::cell::{Cell, RefCell};

use niwoe_config::ThemeConfig;
use niwoe_i18n::{mark, t};
use niwoe_tokens::QuickSettings;
use niwoe_ui::effect::{measure_text, truncate_to_fit};

pub(crate) use crate::card_parts::Direction;
use crate::{
    card_parts::{heading, hit, neighbour, rect, tile, BORDER, CAPTION, TILE_RADIUS},
    glass_kit::{draw_symbol, outline, text_at, Ink},
    popup_card::draw_card_body,
    Painter, Rect,
};

const Q: QuickSettings = QuickSettings::DEFAULT;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SessionHit {
    Lock,
    Sleep,
    Logout,
    Restart,
    PowerOff,
}

pub(crate) struct SessionState<'a> {
    /// The id of the session action chosen once (`SESSION_ACTIONS`).
    pub(crate) armed: Option<&'a str>,
    /// logind offers suspend.
    pub(crate) can_suspend: bool,
    /// A restart finishes an update.
    pub(crate) restart: Option<&'a crate::restart_required::RestartNeed>,
}

thread_local! {
    /// The tiles as last drawn, in reading order.
    static TILES: RefCell<Vec<(Rect, SessionHit)>> = const { RefCell::new(Vec::new()) };
    static FOCUS: Cell<Option<SessionHit>> = const { Cell::new(None) };
}

/// The restart note when the marker gave no reason of its own.
const RESTART_NOTE: &str = mark!("A restart finishes an update.");
const RELOGIN_NOTE: &str = mark!("Logging out and in finishes an update.");

/// What the marker says about the restart, or the usual note.
pub(crate) fn restart_note(need: &crate::restart_required::RestartNeed) -> &str {
    need.reason.as_deref().unwrap_or_else(|| {
        niwoe_i18n::tr(if need.relogin {
            RELOGIN_NOTE
        } else {
            RESTART_NOTE
        })
    })
}

/// The hit for a session action of `SESSION_ACTIONS`.
fn target(id: &str) -> Option<SessionHit> {
    Some(match id {
        "power-lock" => SessionHit::Lock,
        "power-sleep" => SessionHit::Sleep,
        "power-logout" => SessionHit::Logout,
        "power-restart" => SessionHit::Restart,
        "power-off" => SessionHit::PowerOff,
        _ => return None,
    })
}

/// The first row ends the session or pauses the machine, the second stops
/// it. Each row splits the width evenly.
fn row_of(id: &str) -> i32 {
    i32::from(matches!(id, "power-restart" | "power-off"))
}

/// "Bestätigen" on the action chosen once. Locking runs at once.
fn tile_label<'a>(id: &str, label: &'a str, armed: Option<&str>) -> &'a str {
    if armed == Some(id) && id != "power-lock" {
        t!("Confirm")
    } else {
        label
    }
}

/// Sleep is left out when logind does not offer it.
fn shown(id: &str, state: &SessionState<'_>) -> bool {
    id != "power-sleep" || state.can_suspend
}

/// The symbol's colour: power off warns in the error colour (approved
/// draft), a restart that finishes an update is in the accent, the rest
/// in the text colour.
fn symbol_color(id: &str, marked: bool, ink: &Ink) -> niwoe_ui::style::Color {
    if marked {
        ink.accent
    } else if id == "power-off" {
        ink.error
    } else {
        ink.text
    }
}

/// The card's height for what it shows.
pub(crate) fn card_height(state: &SessionState<'_>) -> u32 {
    Q.session_card_height(state.restart.is_some()) as u32
}

/// Paint the menu; an action chosen once reads "Bestätigen", choosing it
/// again runs it.
pub(crate) fn draw(painter: &mut Painter<'_>, theme: &ThemeConfig, state: &SessionState<'_>) {
    draw_card_body(painter, theme);
    TILES.with(|tiles| tiles.borrow_mut().clear());
    let ink = crate::glass_kit::bgra(crate::glass_kit::ink(
        &crate::ui::tokens::glass_theme_from_config(theme),
        theme,
    ));
    let Some(mut pm) = painter.pixmap() else {
        return;
    };
    let pm = &mut pm;
    let (x, w) = (Q.padding, Q.width - 2 * Q.padding);
    let top = heading(pm, &ink, (x, Q.padding, w), t!("Session"), None);
    for row in 0..Q.session_rows {
        let in_row = || {
            crate::settings_view::SESSION_ACTIONS
                .iter()
                .filter(move |(id, _, _)| row_of(id) == row && shown(id, state))
        };
        let count = in_row().count() as i32;
        if count == 0 {
            continue;
        }
        let cell_w = (w - (count - 1) * Q.tile_gap) / count;
        let y = top + row * (Q.session_height + Q.tile_gap);
        for (i, (id, label, symbol)) in in_row().enumerate() {
            let Some(target) = target(id) else {
                continue;
            };
            let label = niwoe_i18n::tr(label);
            let i = i as i32;
            let cell_x = x + i * (cell_w + Q.tile_gap);
            // The last tile takes the rounding rest.
            let width = if i == count - 1 {
                x + w - cell_x
            } else {
                cell_w
            };
            let cell = rect(cell_x, y, width, Q.session_height);
            let text = tile_label(id, label, state.armed);
            let marked = state.restart.is_some_and(|need| need.action() == *id);
            tile(pm, &ink, cell, text != label);
            if marked {
                outline(pm, cell, ink.accent, TILE_RADIUS, BORDER);
            }
            let size = Q.icon_size;
            let gap = Q.icon_box_radius;
            let icon_y = cell.y + (cell.height - size - gap - Q.label_height) / 2;
            let icon_x = cell.x + (cell.width - size) / 2;
            let color = symbol_color(id, marked, &ink);
            draw_symbol(pm, *symbol, icon_x, icon_y, size, color);
            let text = truncate_to_fit(text, cell.width - 2 * Q.tile_padding, CAPTION);
            let label_x = cell.x + (cell.width - measure_text(&text, CAPTION).0) / 2;
            let label_rect = rect(cell.x, icon_y + size + gap, cell.width, Q.label_height);
            text_at(pm, &text, label_x, label_rect, CAPTION, ink.text);
            TILES.with(|tiles| tiles.borrow_mut().push((hit(cell), target)));
        }
    }
    if let Some(need) = state.restart {
        let note = truncate_to_fit(restart_note(need), w, CAPTION);
        let line = rect(x, top + Q.session_block() + Q.label_gap, w, Q.label_height);
        text_at(pm, &note, x, line, CAPTION, ink.text);
    }
    if let Some(focused) = focused_action() {
        let found = TILES.with(|tiles| {
            let tiles = tiles.borrow();
            tiles.iter().find(|(_, h)| *h == focused).map(|(r, _)| *r)
        });
        if let Some(rect) = found {
            painter.focus(rect, theme.colors.accent, TILE_RADIUS);
        }
    }
}

pub(crate) fn hit_test(x: f64, y: f64) -> Option<SessionHit> {
    TILES.with(|tiles| {
        let tiles = tiles.borrow();
        tiles
            .iter()
            .find(|(r, _)| r.contains(x, y))
            .map(|(_, h)| *h)
    })
}

pub(crate) fn reset_focus() {
    FOCUS.with(|focus| focus.set(None));
}

/// The focused action, while its tile is shown.
pub(crate) fn focused_action() -> Option<SessionHit> {
    let current = FOCUS.with(Cell::get)?;
    TILES
        .with(|tiles| tiles.borrow().iter().any(|(_, h)| *h == current))
        .then_some(current)
}

pub(crate) fn focus_next(back: bool) {
    TILES.with(|tiles| {
        let tiles = tiles.borrow();
        let count = tiles.len();
        if count == 0 {
            return;
        }
        let at = FOCUS
            .with(Cell::get)
            .and_then(|current| tiles.iter().position(|(_, h)| *h == current));
        let next = match (at, back) {
            (None, false) => 0,
            (None, true) => count - 1,
            (Some(i), false) => (i + 1) % count,
            (Some(i), true) => (i + count - 1) % count,
        };
        FOCUS.with(|focus| focus.set(Some(tiles[next].1)));
    });
}

/// Move the focus to the tile next to the focused one in `direction`. At an
/// edge it stays; without a focus the first (Right, Down) or the last
/// (Left, Up) is taken.
pub(crate) fn focus_towards(direction: Direction) {
    let Some(current) = focused_action() else {
        focus_next(matches!(direction, Direction::Left | Direction::Up));
        return;
    };
    TILES.with(|tiles| {
        let tiles = tiles.borrow();
        let rects: Vec<Rect> = tiles.iter().map(|(rect, _)| *rect).collect();
        let from = tiles.iter().position(|(_, h)| *h == current);
        if let Some(next) = from.and_then(|from| neighbour(&rects, from, direction)) {
            FOCUS.with(|focus| focus.set(Some(tiles[next].1)));
        }
    });
}

#[cfg(test)]
#[path = "session_menu_tests.rs"]
mod tests;
