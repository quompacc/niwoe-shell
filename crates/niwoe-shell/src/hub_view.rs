//! The Hub: a glass card below the bar with search, programs, open windows
//! and this device (approved draft, round 4). While searching, the result
//! list replaces everything below the search field.
//!
//! Drawing and hit-testing share one layout, computed from the tokens at
//! the card's design size; smaller screens get the same picture scaled.
use crate::hub_state::{Group, ResultRow, Target};
use crate::panel::PinnedApp;
use crate::sysinfo::hardware::Part;
use crate::wayland::{WindowInfo, WorkspaceEntry};
use niwoe_tokens::{Controls, Hub, Typography};
use niwoe_ui::{
    effect::{
        measure_text, paint_border, paint_fill, paint_text, rounded_rect_path, symbol_icon,
        truncate_to_fit, Symbol,
    },
    paint::Rect,
    style::Color,
};
use tiny_skia::{PixmapMut, PixmapPaint, Transform};

const H: Hub = Hub::DEFAULT;
const CAPTION: f32 = Typography::DEFAULT.caption_size as f32;
const BODY: f32 = Typography::DEFAULT.body_size as f32;
/// The query and placeholder: a step above body text, as in the draft.
const QUERY: f32 = Typography::DEFAULT.body_size as f32 + 1.0;
/// Room between an icon and its text, and around small parts.
const GAP: i32 = niwoe_tokens::Spacing::DEFAULT.md;
const SMALL_GAP: i32 = niwoe_tokens::Spacing::DEFAULT.xs;

/// What the Hub shows; borrowed from the shell for one draw.
pub(crate) struct HubInput<'a> {
    pub pinned: &'a [PinnedApp],
    pub windows: &'a [WindowInfo],
    pub focused_window: Option<&'a str>,
    pub workspaces: &'a [WorkspaceEntry],
    pub hardware: &'a [(Part, String)],
    pub apps: &'a [crate::launcher::DesktopApp],
    pub icons: &'a crate::icons::IconCache,
    pub selected: Option<usize>,
    pub hovered: Option<usize>,
    /// Searching or "Alle Programme": the result list is shown.
    pub searching: bool,
    pub query: &'a str,
    pub results: &'a [ResultRow],
}

/// Where everything sits on the card at rest.
pub(crate) struct Layout {
    pub search: Rect,
    pub apps_label: Rect,
    pub all_apps: Rect,
    pub tiles: [Rect; H.tiles()],
    pub windows_label: Rect,
    pub all_windows: Rect,
    pub rows: [Rect; H.window_rows as usize],
    pub device_label: Rect,
    pub device: Rect,
}

pub(crate) fn layout(width: u32) -> Layout {
    let inner = width as i32 - 2 * H.padding;
    let x = H.padding;
    let search = Rect {
        x,
        y: H.padding,
        width: inner,
        height: H.search_height,
    };
    let middle = search.y + search.height + H.section_gap;
    let shares = H.apps_share + H.windows_share;
    let apps_w = (inner - H.column_gap) * H.apps_share / shares;
    let windows_x = x + apps_w + H.column_gap;
    let windows_w = x + inner - windows_x;
    let label = |x, width| Rect {
        x,
        y: middle,
        width,
        height: H.label_height,
    };
    let content_y = middle + H.label_height + H.label_gap;
    let tile_w = (apps_w - (H.tile_columns - 1) * H.tile_gap) / H.tile_columns;
    let tiles = std::array::from_fn(|i| {
        let (col, row) = (i as i32 % H.tile_columns, i as i32 / H.tile_columns);
        Rect {
            x: x + col * (tile_w + H.tile_gap),
            y: content_y + row * (H.tile_height + H.tile_gap),
            width: tile_w,
            height: H.tile_height,
        }
    });
    let rows = std::array::from_fn(|i| Rect {
        x: windows_x,
        y: content_y + i as i32 * (H.row_height + H.row_gap),
        width: windows_w,
        height: H.row_height,
    });
    let device_y = middle + H.middle_height() + H.section_gap;
    let link = |label: Rect, text: &str| {
        let w = measure_text(text, BODY - 1.0).0;
        Rect {
            x: label.x + label.width - w,
            width: w,
            ..label
        }
    };
    let apps_label = label(x, apps_w);
    let windows_label = label(windows_x, windows_w);
    let device_label = Rect {
        x,
        y: device_y,
        width: inner,
        height: H.label_height,
    };
    Layout {
        search,
        all_apps: link(apps_label, ALL_APPS),
        apps_label,
        tiles,
        all_windows: link(windows_label, ALL_WINDOWS),
        windows_label,
        rows,
        device: Rect {
            x,
            y: device_y + H.label_height + H.label_gap,
            width: inner,
            height: H.device_height,
        },
        device_label,
    }
}

const ALL_APPS: &str = "Alle Programme ›";
const ALL_WINDOWS: &str = "Alle anzeigen ›";

/// Tiles and window rows in keyboard order: tiles first. The last tile is
/// always the settings tile, after the pinned programs.
pub(crate) fn rest_items(input_pinned: usize, windows: usize) -> (usize, usize) {
    (
        input_pinned.min(H.tiles() - 1) + 1,
        windows.min(H.window_rows as usize),
    )
}

/// What tile `index` opens, with `tiles` tiles in all.
pub(crate) fn tile_target(index: usize, tiles: usize) -> Target {
    if index + 1 == tiles {
        Target::SettingsHome
    } else {
        Target::Pinned(index)
    }
}

const SETTINGS_TILE: &str = "Einstellungen";
const SETTINGS_ICON: &str = "preferences-system";

/// What a click at rest lands on; `index` counts tiles, then windows.
pub(crate) fn hit_rest(
    x: i32,
    y: i32,
    width: u32,
    pinned: usize,
    windows: &[WindowInfo],
) -> Option<(Option<usize>, Target)> {
    let l = layout(width);
    let inside = |r: &Rect| x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height;
    let (tiles, rows) = rest_items(pinned, windows.len());
    if inside(&l.all_apps) {
        return Some((None, Target::AllApps));
    }
    if windows.len() > rows && inside(&l.all_windows) {
        return Some((None, Target::AllWindows));
    }
    if let Some(i) = l.tiles[..tiles].iter().position(inside) {
        return Some((Some(i), tile_target(i, tiles)));
    }
    let i = l.rows[..rows].iter().position(inside)?;
    Some((Some(tiles + i), Target::Window(windows[i].id.clone())))
}

pub(crate) fn draw_hub(
    canvas: &mut [u8],
    width: u32,
    height: u32,
    input: &HubInput<'_>,
    config: &niwoe_config::ThemeConfig,
) {
    if canvas.len() != width as usize * height as usize * 4 {
        return;
    }
    let Some(mut image) = crate::render_scratch::pixmap(width, height) else {
        return;
    };
    let mut pm = image.as_mut();
    let theme = crate::ui::tokens::glass_theme_from_config(config);
    let ink = Ink::new(&theme, config);
    let area = Rect {
        x: 0,
        y: 0,
        width: width as i32,
        height: height as i32,
    };
    let radius =
        crate::ui::tokens::surface_radius_from_config(config, niwoe_config::ThemeSurface::Launcher);
    crate::glass_card::paint_glass(
        &mut pm,
        area,
        radius,
        config,
        niwoe_config::ThemeSurface::Launcher,
    );
    let l = layout(width);
    draw_search_field(&mut pm, l.search, input, &ink);
    if input.searching {
        search::draw_results(&mut pm, width, height, input, &ink);
    } else {
        draw_rest(&mut pm, &l, input, &ink);
    }
    for (rgba, bgra) in image
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .zip(canvas.as_chunks_mut::<4>().0)
    {
        bgra.copy_from_slice(&[rgba[2], rgba[1], rgba[0], rgba[3]]);
    }
}

/// The colors of one draw.
struct Ink {
    text: Color,
    dim: Color,
    accent: Color,
    fill: Color,
    selected: Color,
    accent_soft: Color,
    border: Color,
}

impl Ink {
    fn new(theme: &niwoe_ui::Theme, config: &niwoe_config::ThemeConfig) -> Self {
        let p = theme.palette;
        Self {
            text: p.text,
            dim: p.text_dim,
            accent: p.accent,
            fill: with_alpha(p.text, H.fill_alpha),
            selected: with_alpha(p.text, H.selected_alpha),
            accent_soft: with_alpha(p.accent, H.accent_alpha),
            border: crate::ui::tokens::glass_border_from_config(config),
        }
    }
}

fn with_alpha(color: Color, a: u8) -> Color {
    Color { a, ..color }
}

fn fill(pm: &mut PixmapMut<'_>, rect: Rect, color: Color, radius: i32) {
    if let Some(path) = rounded_rect_path(rect, radius) {
        paint_fill(pm, &path, color);
    }
}

fn outline(pm: &mut PixmapMut<'_>, rect: Rect, color: Color, radius: i32, width: f32) {
    if let Some(path) = rounded_rect_path(rect, radius) {
        paint_border(pm, &path, color, width);
    }
}

/// Text vertically centered in `rect`, starting at `x`.
fn text_at(pm: &mut PixmapMut<'_>, text: &str, x: i32, rect: Rect, size: f32, color: Color) {
    let (ascent, descent) = niwoe_ui::effect::ui_line_metrics(size);
    let baseline = (rect.y as f32 + (rect.height as f32 + ascent + descent) / 2.0).round();
    paint_text(pm, text, x, baseline as i32, size, color);
}

fn draw_symbol(pm: &mut PixmapMut<'_>, symbol: Symbol, x: i32, y: i32, size: i32, color: Color) {
    if let Some(icon) = symbol_icon(symbol, color, size as u32) {
        pm.draw_pixmap(
            x,
            y,
            icon.as_ref().as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }
}

fn section_label(pm: &mut PixmapMut<'_>, rect: Rect, text: &str, ink: &Ink) {
    text_at(pm, &text.to_uppercase(), rect.x, rect, CAPTION, ink.dim);
}

fn draw_search_field(pm: &mut PixmapMut<'_>, rect: Rect, input: &HubInput<'_>, ink: &Ink) {
    let radius = rect.height / 2;
    fill(pm, rect, ink.fill, radius);
    outline(pm, rect, ink.border, radius, Controls::BORDER as f32);
    // The field always has the focus: typing anywhere in the Hub searches.
    let ring = Controls::FOCUS_INSET + Controls::FOCUS_WIDTH;
    let focus = Rect {
        x: rect.x - ring,
        y: rect.y - ring,
        width: rect.width + 2 * ring,
        height: rect.height + 2 * ring,
    };
    outline(
        pm,
        focus,
        ink.accent,
        radius + ring,
        Controls::FOCUS_WIDTH as f32,
    );
    let icon = Controls::SYMBOL_SIZE as i32;
    let pad = niwoe_tokens::Spacing::DEFAULT.lg;
    draw_symbol(
        pm,
        Symbol::Search,
        rect.x + pad,
        rect.y + (rect.height - icon) / 2,
        icon,
        ink.dim,
    );
    let hint = match (input.searching, input.query.is_empty()) {
        (false, _) => "Super + Leertaste",
        (true, true) => "Esc zurück",
        (true, false) => "Esc schließt",
    };
    let hint_w = measure_text(hint, CAPTION).0;
    let hint_x = rect.x + rect.width - pad - hint_w;
    text_at(pm, hint, hint_x, rect, CAPTION, ink.dim);
    let text_x = rect.x + pad + icon + GAP;
    let room = hint_x - GAP - text_x;
    if input.query.is_empty() {
        let placeholder = if input.searching {
            "Alle Programme"
        } else {
            "Programme, Fenster und Einstellungen suchen"
        };
        text_at(
            pm,
            &truncate_to_fit(placeholder, room, QUERY),
            text_x,
            rect,
            QUERY,
            ink.dim,
        );
    } else {
        let query = truncate_to_fit(input.query, room, QUERY);
        text_at(pm, &query, text_x, rect, QUERY, ink.text);
        // A still caret after the query; nothing blinks.
        let caret_x = text_x + measure_text(&query, QUERY).0 + 1;
        fill(
            pm,
            Rect {
                x: caret_x,
                y: rect.y + (rect.height - QUERY as i32 - SMALL_GAP) / 2,
                width: Controls::FOCUS_WIDTH,
                height: QUERY as i32 + SMALL_GAP,
            },
            ink.text,
            0,
        );
    }
}

/// One program tile: icon above, name below.
#[allow(clippy::too_many_arguments)]
fn draw_tile(
    pm: &mut PixmapMut<'_>,
    rect: Rect,
    marked: bool,
    label: &str,
    icon: Option<&str>,
    fallback: Symbol,
    icons: &crate::icons::IconCache,
    ink: &Ink,
) {
    fill(
        pm,
        rect,
        if marked { ink.selected } else { ink.fill },
        H.tile_radius,
    );
    outline(pm, rect, ink.border, H.tile_radius, Controls::BORDER as f32);
    let icon_area = Rect {
        y: rect.y + GAP / 2,
        height: rect.height - H.label_height - GAP,
        ..rect
    };
    draw_app_icon(
        pm,
        icons,
        icon,
        icon_area,
        H.tile_icon_size,
        fallback,
        ink.accent,
    );
    let label = truncate_to_fit(label, rect.width - GAP, BODY - 1.0);
    let label_w = measure_text(&label, BODY - 1.0).0;
    let label_row = Rect {
        y: rect.y + rect.height - H.label_height - GAP,
        height: H.label_height,
        ..rect
    };
    text_at(
        pm,
        &label,
        rect.x + (rect.width - label_w) / 2,
        label_row,
        BODY - 1.0,
        ink.text,
    );
}

fn draw_rest(pm: &mut PixmapMut<'_>, l: &Layout, input: &HubInput<'_>, ink: &Ink) {
    let (tiles, rows) = rest_items(input.pinned.len(), input.windows.len());
    let marked = |i: usize| input.selected == Some(i) || input.hovered == Some(i);

    section_label(pm, l.apps_label, "Programme", ink);
    text_at(
        pm,
        ALL_APPS,
        l.all_apps.x,
        l.all_apps,
        BODY - 1.0,
        ink.accent,
    );
    let settings = (SETTINGS_TILE, Some(SETTINGS_ICON), Symbol::Settings);
    let entries = input
        .pinned
        .iter()
        .take(tiles - 1)
        .map(|app| (app.label.as_str(), app.icon_name.as_deref(), Symbol::App))
        .chain(std::iter::once(settings));
    for (i, (rect, (label, icon, fallback))) in l.tiles.iter().zip(entries).enumerate() {
        draw_tile(
            pm,
            *rect,
            marked(i),
            label,
            icon,
            fallback,
            input.icons,
            ink,
        );
    }

    let count = input.windows.len();
    section_label(
        pm,
        l.windows_label,
        &format!("Offene Fenster · {count}"),
        ink,
    );
    if count > rows {
        text_at(
            pm,
            ALL_WINDOWS,
            l.all_windows.x,
            l.all_windows,
            BODY - 1.0,
            ink.accent,
        );
    }
    for (i, (rect, w)) in l.rows.iter().zip(input.windows).take(rows).enumerate() {
        let focused = input.focused_window == Some(w.id.as_str());
        if marked(tiles + i) || focused {
            fill(pm, *rect, ink.selected, H.row_radius);
        }
        let place = crate::hub_state::workspace_label(w.workspace, input.workspaces);
        let name = crate::hub_state::window_name(w);
        // A title that only repeats the program name says nothing new.
        let detail = if w.title == name {
            ""
        } else {
            w.title.as_str()
        };
        row(
            pm,
            *rect,
            RowText {
                title: &name,
                matched: None,
                detail,
                right: &place,
                enter: false,
            },
            |pm, r| {
                icon_box(
                    pm,
                    r,
                    input.icons,
                    window_icon(w, input.apps),
                    Symbol::Window,
                    false,
                    ink,
                )
            },
            ink,
        );
    }
    if count == 0 {
        text_at(
            pm,
            "Keine offenen Fenster",
            l.rows[0].x + GAP,
            l.rows[0],
            BODY - 1.0,
            ink.dim,
        );
    }

    section_label(pm, l.device_label, "Dieses Gerät", ink);
    device::draw_device(pm, l.device, input.hardware, ink);
}

/// The group heading in the result list.
fn group_label(pm: &mut PixmapMut<'_>, rect: Rect, group: Group, ink: &Ink) {
    section_label(pm, rect, group.label(), ink);
}

#[path = "hub_view/device.rs"]
mod device;
#[path = "hub_view/rows.rs"]
mod rows;
use rows::*;
#[path = "hub_view/search.rs"]
pub(crate) mod search;
#[cfg(test)]
mod tests;
