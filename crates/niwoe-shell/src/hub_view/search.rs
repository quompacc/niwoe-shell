//! The Hub's result list: grouped rows below the search field, the first
//! match selected, key hints at the bottom. Drawing and hit-testing walk
//! the same placement.
use super::*;

/// One placed line of the result list.
pub(crate) enum Placed {
    Heading(Group, Rect),
    Row(usize, Rect),
}

/// Top and bottom of the list area.
fn list_area(width: u32, height: u32) -> Rect {
    let l = layout(width);
    let top = l.search.y + l.search.height + H.section_gap;
    let bottom = height as i32 - H.padding - H.hint_height - H.group_gap;
    Rect {
        x: l.search.x,
        y: top,
        width: l.search.width,
        height: (bottom - top).max(0),
    }
}

/// Walk the visible lines. The list starts at the earliest row that still
/// keeps `selected` in view; a group shown from its middle repeats its
/// heading. Nothing is collected: `f` sees each line in order.
pub(crate) fn place(
    rows: &[ResultRow],
    selected: usize,
    width: u32,
    height: u32,
    mut f: impl FnMut(Placed),
) {
    let area = list_area(width, height);
    let heading = H.label_height + H.group_label_gap;
    // Height from row `start` through row `end`, headings included.
    let span = |start: usize, end: usize| {
        let mut h = 0;
        for i in start..=end {
            if i == start || rows[i].group != rows[i - 1].group {
                if i != start {
                    h += H.group_gap;
                }
                h += heading;
            }
            h += H.result_height;
        }
        h
    };
    let selected = selected.min(rows.len().saturating_sub(1));
    let mut start = 0;
    while start < selected && span(start, selected) > area.height {
        start += 1;
    }
    let mut y = area.y;
    for i in start..rows.len() {
        let new_group = i == start || rows[i].group != rows[i - 1].group;
        let needed = H.result_height + if new_group { heading + H.group_gap } else { 0 };
        if y + needed - H.group_gap > area.y + area.height {
            break;
        }
        if new_group {
            if i != start {
                y += H.group_gap;
            }
            f(Placed::Heading(
                rows[i].group,
                Rect {
                    x: area.x,
                    y,
                    width: area.width,
                    height: H.label_height,
                },
            ));
            y += heading;
        }
        f(Placed::Row(
            i,
            Rect {
                x: area.x,
                y,
                width: area.width,
                height: H.result_height,
            },
        ));
        y += H.result_height;
    }
}

/// The result row at a point.
pub(crate) fn hit_result(
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    rows: &[ResultRow],
    selected: usize,
) -> Option<usize> {
    let mut found = None;
    place(rows, selected, width, height, |p| {
        if let Placed::Row(i, r) = p {
            if x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height {
                found = Some(i);
            }
        }
    });
    found
}

pub(super) fn draw_results(
    pm: &mut PixmapMut<'_>,
    width: u32,
    height: u32,
    input: &HubInput<'_>,
    ink: &Ink,
) {
    let selected = input.selected.unwrap_or(0);
    let area = list_area(width, height);
    if input.results.is_empty() {
        let line = Rect {
            height: H.result_height,
            ..area
        };
        text_at(pm, "Nichts gefunden", area.x + GAP, line, BODY, ink.dim);
    }
    place(input.results, selected, width, height, |p| match p {
        Placed::Heading(group, rect) => group_label(pm, rect, group, ink),
        Placed::Row(i, rect) => {
            let r = &input.results[i];
            let is_selected = i == selected;
            if is_selected || input.hovered == Some(i) {
                fill(pm, rect, ink.selected, H.row_radius);
            }
            let hint = if is_selected { "Öffnen" } else { "" };
            let keys = match &r.target {
                Target::Shortcut(id) => input
                    .shortcuts
                    .iter()
                    .find(|s| &s.id == id)
                    .map_or(&[][..], |s| s.keys.as_slice()),
                _ => &[],
            };
            let caps_end = row(
                pm,
                rect,
                RowText {
                    title: &r.title,
                    matched: r.matched,
                    detail: &r.detail,
                    right: hint,
                    enter: is_selected,
                    extra: crate::keycaps::width(keys),
                },
                |pm, b| result_icon(pm, b, r, input, ink),
                ink,
            );
            crate::keycaps::draw(pm, keys, caps_end, rect, ink);
            if is_selected {
                let icon = Controls::SYMBOL_SIZE as i32;
                draw_symbol(
                    pm,
                    Symbol::Enter,
                    rect.x + rect.width - GAP - icon,
                    rect.y + (rect.height - icon) / 2,
                    icon,
                    ink.dim,
                );
            }
        }
    });
    let hints = Rect {
        x: area.x + GAP,
        y: height as i32 - H.padding - H.hint_height,
        width: area.width,
        height: H.hint_height,
    };
    let mut x = hints.x;
    for hint in ["↑ ↓ wählen", "Enter öffnen", "Esc zurück"] {
        text_at(pm, hint, x, hints, CAPTION, ink.dim);
        x += measure_text(hint, CAPTION).0 + niwoe_tokens::Spacing::DEFAULT.xl;
    }
}

fn result_icon(pm: &mut PixmapMut<'_>, rect: Rect, r: &ResultRow, input: &HubInput<'_>, ink: &Ink) {
    match &r.target {
        Target::App(id) => {
            let name = input
                .apps
                .iter()
                .find(|a| &crate::hub_state::app_identity(a) == id)
                .and_then(|a| a.icon_name.as_deref());
            icon_box(pm, rect, input.icons, name, Symbol::App, true, ink);
        }
        Target::Window(id) => {
            let name = input
                .windows
                .iter()
                .find(|w| &w.id == id)
                .and_then(|w| window_icon(w, input.apps));
            icon_box(pm, rect, input.icons, name, Symbol::Window, false, ink);
        }
        Target::Shortcut(_) => icon_box(pm, rect, input.icons, None, Symbol::Shortcut, false, ink),
        // A settings page shows the symbol of its sidebar entry.
        Target::Settings(category) => {
            let symbol = crate::control_center::Page::for_settings(*category).icon();
            icon_box(pm, rect, input.icons, None, symbol, false, ink);
        }
        _ => icon_box(pm, rect, input.icons, None, Symbol::Settings, false, ink),
    }
}
