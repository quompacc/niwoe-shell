//! The Hub's result list: grouped rows below the search field, the first
//! match selected, key hints at the bottom. Drawing and hit-testing walk
//! the same placement.
use super::*;
use niwoe_i18n::{mark, t};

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

/// t!("Install") on a row "Im Store", at the row's right end.
const INSTALL: &str = mark!("Install");

pub(crate) fn install_pill(row: Rect) -> Rect {
    let s = niwoe_tokens::Store::DEFAULT;
    let width = measure_text(niwoe_i18n::tr(INSTALL), BODY).0 + s.action_pad * 2;
    Rect {
        x: row.x + row.width - GAP - width,
        y: row.y + (row.height - s.action_height) / 2,
        width,
        height: s.action_height,
    }
}

/// The program whose t!("Install") is at a point.
pub(crate) fn hit_install(
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    rows: &[ResultRow],
    selected: usize,
) -> Option<String> {
    let mut found = None;
    place(rows, selected, width, height, |p| {
        if let Placed::Row(i, r) = p {
            let pill = install_pill(r);
            if let Target::StoreProgram(package) = &rows[i].target {
                if x >= pill.x && x < pill.x + pill.width && y >= pill.y && y < pill.y + pill.height
                {
                    found = Some(package.clone());
                }
            }
        }
    });
    found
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
    if input.central && input.query.is_empty() {
        return; // Only its field, until something is typed.
    }
    let selected = input.selected.unwrap_or(0);
    let area = list_area(width, height);
    if input.results.is_empty() {
        let line = Rect {
            height: H.result_height,
            ..area
        };
        text_at(pm, t!("Nothing found"), area.x + GAP, line, BODY, ink.dim);
    }
    place(input.results, selected, width, height, |p| match p {
        Placed::Heading(group, rect) => group_label(pm, rect, group, ink),
        Placed::Row(i, rect) => {
            let r = &input.results[i];
            let is_selected = i == selected;
            if is_selected || input.hovered == Some(i) {
                fill(pm, rect, ink.selected, H.row_radius);
            }
            let offer = matches!(r.target, Target::StoreProgram(_));
            let hint = match r.target {
                _ if !is_selected || offer => "",
                Target::Clip(_) => t!("Copy"),
                Target::ClipClear | Target::ClipSwitch => "",
                _ => t!("Open"),
            };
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
                    enter: is_selected && !offer,
                    extra: if offer {
                        install_pill(rect).width
                    } else {
                        crate::keycaps::width(keys)
                    },
                },
                |pm, b| result_icon(pm, b, r, input, ink),
                ink,
            );
            crate::keycaps::draw(pm, keys, caps_end, rect, ink);
            if offer {
                let pill = install_pill(rect);
                fill(pm, pill, ink.control, niwoe_tokens::Radius::DEFAULT.md);
                outline(
                    pm,
                    pill,
                    ink.rim,
                    niwoe_tokens::Radius::DEFAULT.md,
                    Controls::BORDER as f32,
                );
                let w = measure_text(niwoe_i18n::tr(INSTALL), BODY).0;
                text_at(
                    pm,
                    niwoe_i18n::tr(INSTALL),
                    pill.x + (pill.width - w) / 2,
                    pill,
                    BODY,
                    ink.text,
                );
            } else if is_selected {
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
    let hints_for: &[&str] = if input.clipboard.is_some() {
        &[
            t!("↑ ↓ select"),
            t!("Enter copy, then paste with Ctrl+V"),
            t!("Del forget"),
            t!("Esc back"),
        ]
    } else {
        let esc = if input.central {
            t!("Esc closes")
        } else {
            t!("Esc back")
        };
        &[t!("↑ ↓ select"), t!("Enter open"), esc]
    };
    for hint in hints_for {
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
        // A program not installed yet: the catalogue's icon, else its
        // initial, as in the store.
        Target::StoreProgram(package) => {
            fill(pm, rect, ink.accent_soft, H.icon_box_radius);
            let size = H.app_icon_size as u32;
            if let Some(icon) = crate::store::art::get(package, size) {
                let inset = (rect.width - H.app_icon_size) / 2;
                niwoe_ui::effect::paint_image_contain(
                    pm,
                    &icon,
                    Rect {
                        x: rect.x + inset,
                        y: rect.y + (rect.height - H.app_icon_size) / 2,
                        width: H.app_icon_size,
                        height: H.app_icon_size,
                    },
                );
                return;
            }
            let letter = niwoe_ui::widget::collection::Mark::letter(&r.title);
            if let Some(letter) = letter.letter_text() {
                let w = measure_text(letter, BODY).0;
                text_at(
                    pm,
                    letter,
                    rect.x + (rect.width - w) / 2,
                    rect,
                    BODY,
                    ink.accent,
                );
            }
        }
        Target::StoreSearch(_) => icon_box(pm, rect, input.icons, None, Symbol::Search, false, ink),
        Target::Store(section) => {
            icon_box(pm, rect, input.icons, None, section.symbol(), false, ink);
        }
        Target::Clip(id) => {
            let Some(history) = input.clipboard else {
                return;
            };
            match history.thumb(*id) {
                Some(thumb) => {
                    fill(pm, rect, ink.fill, H.icon_box_radius);
                    niwoe_ui::effect::paint_image_contain(pm, thumb, rect);
                }
                None => icon_box(pm, rect, input.icons, None, history.symbol(*id), false, ink),
            }
        }
        Target::Clipboard | Target::ClipSwitch => {
            icon_box(pm, rect, input.icons, None, Symbol::History, false, ink);
        }
        Target::ClipClear => icon_box(pm, rect, input.icons, None, Symbol::Close, false, ink),
        // A settings page shows the symbol of its sidebar entry.
        Target::Settings(category) => {
            let symbol = crate::control_center::Page::for_settings(*category).icon();
            icon_box(pm, rect, input.icons, None, symbol, false, ink);
        }
        _ => icon_box(pm, rect, input.icons, None, Symbol::Settings, false, ink),
    }
}
