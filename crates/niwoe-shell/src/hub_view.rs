//! The Hub: a glass card below the bar with search, programs, open windows,
//! entries to the settings and this device (approved drafts, rounds 4 and
//! 6). The settings open in the same card, made wider. While searching, the
//! result list replaces everything below the search field.
//! Drawing and hit-testing share one layout, computed from the tokens at
//! the card's design size; smaller screens get the same picture scaled.
use crate::glass_kit::{draw_symbol, fill, outline, section_label, text_at, Ink};
use crate::hub_state::{Group, ResultRow, Target};
use crate::panel::PinnedApp;
use crate::settings_view::SettingsCategory;
use crate::sysinfo::hardware::Part;
use crate::wayland::WindowInfo;
use niwoe_i18n::{mark, t, tr};
use niwoe_tokens::{Controls, Hub, Typography};
use niwoe_ui::{
    effect::{measure_text, paint_icon, truncate_to_fit, Symbol},
    paint::Rect,
    style::Color,
};
use tiny_skia::PixmapMut;

const H: Hub = Hub::DEFAULT;
const CAPTION: f32 = Typography::DEFAULT.caption_size as f32;
const BODY: f32 = Typography::DEFAULT.body_size as f32;
/// Room between an icon and its text, and around small parts.
const GAP: i32 = niwoe_tokens::Spacing::DEFAULT.md;
const SMALL_GAP: i32 = niwoe_tokens::Spacing::DEFAULT.xs;

/// What the Hub shows; borrowed from the shell for one draw.
pub(crate) struct HubInput<'a> {
    pub pinned: &'a [PinnedApp],
    pub windows: &'a [WindowInfo],
    pub focused_window: Option<&'a str>,
    pub hardware: &'a [(Part, String)],
    pub apps: &'a [crate::launcher::DesktopApp],
    pub icons: &'a crate::icons::IconCache,
    pub selected: Option<usize>,
    pub hovered: Option<usize>,
    /// Searching or t!("All apps"): the result list is shown.
    pub searching: bool,
    /// The search alone in the middle of the screen.
    pub central: bool,
    pub query: &'a str,
    pub results: &'a [ResultRow],
    /// The shortcuts the results point at, for their caps.
    pub shortcuts: &'a [crate::shortcuts::Shortcut],
    /// The store card's second line: updates ready, or an invitation.
    pub store_note: &'a str,
    /// The list is the clipboard history.
    pub clipboard: Option<&'a crate::clipboard::History>,
    /// The compact layout: at rest the start menu.
    pub start: Option<crate::start_view::Input<'a>>,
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
    /// The store's card below the tiles, as wide as the programs column
    /// and level with the last window row.
    pub store_card: Rect,
    pub settings_label: Rect,
    pub all_settings: Rect,
    pub shortcuts_link: Rect,
    pub chips: [Rect; H.chip_columns as usize],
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
    let store_card = Rect {
        x,
        y: content_y + H.tile_rows * (H.tile_height + H.tile_gap),
        width: H.tile_columns * (tile_w + H.tile_gap) - H.tile_gap,
        height: H.store_card_height,
    };
    let settings_y = middle + H.middle_height() + H.section_gap;
    let chips_y = settings_y + H.label_height + H.label_gap;
    let chip_w = (inner - (H.chip_columns - 1) * H.tile_gap) / H.chip_columns;
    let chips = std::array::from_fn(|i| Rect {
        x: x + i as i32 * (chip_w + H.tile_gap),
        y: chips_y,
        width: chip_w,
        height: H.chip_height,
    });
    let device_y = chips_y + H.chip_height + H.section_gap;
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
    let full_label = |y| Rect {
        x,
        y,
        width: inner,
        height: H.label_height,
    };
    let settings_label = full_label(settings_y);
    let device_label = full_label(device_y);
    let all_settings = link(settings_label, tr(ALL_SETTINGS));
    let shortcuts_link = Rect {
        x: all_settings.x
            - niwoe_tokens::Spacing::DEFAULT.xl
            - measure_text(tr(SHORTCUTS), BODY - 1.0).0,
        width: measure_text(tr(SHORTCUTS), BODY - 1.0).0,
        ..all_settings
    };
    Layout {
        search,
        all_apps: link(apps_label, tr(ALL_APPS)),
        apps_label,
        tiles,
        all_windows: link(windows_label, tr(ALL_WINDOWS)),
        windows_label,
        rows,
        store_card,
        all_settings,
        shortcuts_link,
        settings_label,
        chips,
        device: Rect {
            x,
            y: device_y + H.label_height + H.label_gap,
            width: inner,
            height: H.device_height,
        },
        device_label,
    }
}

const ALL_APPS: &str = mark!("All apps ›");
/// The store card's title.
const STORE: &str = mark!("Store");
const ALL_WINDOWS: &str = mark!("Show all ›");
const ALL_SETTINGS: &str = mark!("All settings ›");
const SHORTCUTS: &str = mark!("Shortcuts ›");

/// The links beside the settings heading, in keyboard order after the
/// settings row: the shortcuts, then all settings.
pub(crate) const LINKS: [Target; 2] = [
    Target::Settings(SettingsCategory::Shortcuts),
    Target::SettingsHome,
];

/// The settings row: the most used pages (Round 6 draft).
pub(crate) const SETTINGS_CHIPS: [SettingsCategory; H.chip_columns as usize] = [
    SettingsCategory::Theme,
    SettingsCategory::Layout,
    SettingsCategory::Display,
    SettingsCategory::Network,
    SettingsCategory::Sound,
    SettingsCategory::Power,
];

/// What a click at rest lands on: its place in the keyboard order and its
/// target.
pub(crate) fn hit_rest(
    x: i32,
    y: i32,
    width: u32,
    pinned: usize,
    windows: &[WindowInfo],
) -> Option<(Option<usize>, Target)> {
    let l = layout(width);
    let inside = |r: &Rect| x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height;
    let order = RestOrder::new(pinned, windows.len());
    let at = |index: usize| Some((Some(index), order.target(index, windows)?));
    if inside(&l.store_card) {
        return at(order.store());
    }
    if inside(&link_area(l.all_apps)) {
        return at(order.all_apps());
    }
    for (i, rect) in [l.shortcuts_link, l.all_settings].iter().enumerate() {
        if inside(&link_area(*rect)) {
            return at(order.link(i));
        }
    }
    if let Some(i) = l.chips.iter().position(inside) {
        return at(order.chip(i));
    }
    if let Some(index) = order.all_windows() {
        if inside(&link_area(l.all_windows)) {
            return at(index);
        }
    }
    if let Some(i) = l.tiles[..order.tiles].iter().position(inside) {
        return at(i);
    }
    let i = l.rows[..order.rows].iter().position(inside)?;
    at(order.row(i))
}

pub(crate) fn draw_hub(
    canvas: &mut [u8],
    width: u32,
    height: u32,
    input: &HubInput<'_>,
    config: &niwoe_config::ThemeConfig,
) {
    if canvas.len() != niwoe_ui::scale::canvas_bytes(width, height) {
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
    let radius = crate::bar_place::hub_radius(radius);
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
    } else if let Some(start) = &input.start {
        crate::start_view::draw(&mut pm, (width, height), start, &ink);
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

fn draw_search_field(pm: &mut PixmapMut<'_>, rect: Rect, input: &HubInput<'_>, ink: &Ink) {
    // Esc leaves a listing for the Hub at rest, with or without a query.
    let hint = if input.central {
        t!("Esc closes")
    } else if input.searching {
        t!("Esc back")
    } else {
        t!("Super + Space")
    };
    let placeholder = if input.clipboard.is_some() {
        t!("Search what you copied")
    } else if input.searching && !input.central {
        t!("All apps")
    } else {
        t!("Search apps, windows and settings")
    };
    crate::glass_kit::search_pill(
        pm,
        (rect, crate::bar_place::compact()),
        ink,
        input.query,
        placeholder,
        hint,
    );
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
    let order = RestOrder::new(input.pinned.len(), input.windows.len());
    let (tiles, rows) = (order.tiles, order.rows);
    let marked = |i: usize| input.selected == Some(i) || input.hovered == Some(i);

    section_label(pm, l.apps_label, t!("Apps"), ink);
    if marked(order.all_apps()) {
        fill(pm, link_area(l.all_apps), ink.selected, H.row_radius);
    }
    text_at(
        pm,
        tr(ALL_APPS),
        l.all_apps.x,
        l.all_apps,
        BODY - 1.0,
        ink.accent,
    );
    for (i, (rect, app)) in l.tiles.iter().zip(input.pinned).take(tiles).enumerate() {
        draw_tile(
            pm,
            *rect,
            marked(i),
            &app.label,
            app.icon_name.as_deref(),
            Symbol::App,
            input.icons,
            ink,
        );
    }

    let count = input.windows.len();
    section_label(
        pm,
        l.windows_label,
        &t!("Open windows · {count}", count = count),
        ink,
    );
    if let Some(index) = order.all_windows() {
        if marked(index) {
            fill(pm, link_area(l.all_windows), ink.selected, H.row_radius);
        }
        text_at(
            pm,
            tr(ALL_WINDOWS),
            l.all_windows.x,
            l.all_windows,
            BODY - 1.0,
            ink.accent,
        );
    }
    for (i, (rect, w)) in l.rows.iter().zip(input.windows).take(rows).enumerate() {
        let focused = input.focused_window == Some(w.id.as_str());
        if marked(order.row(i)) || focused {
            fill(pm, *rect, ink.selected, H.row_radius);
        }
        let place = crate::hub_state::workspace_label(w);
        let name = crate::hub_state::window_name(w, input.apps);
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
                extra: 0,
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
            t!("No open windows"),
            l.rows[0].x + GAP,
            l.rows[0],
            BODY - 1.0,
            ink.dim,
        );
    }

    draw_store_card(
        pm,
        l.store_card,
        marked(order.store()),
        input.store_note,
        ink,
    );

    section_label(pm, l.settings_label, t!("Settings"), ink);
    for (i, (rect, label)) in [
        (l.shortcuts_link, tr(SHORTCUTS)),
        (l.all_settings, tr(ALL_SETTINGS)),
    ]
    .into_iter()
    .enumerate()
    {
        if marked(order.link(i)) {
            fill(pm, link_area(rect), ink.selected, H.row_radius);
        }
        text_at(pm, label, rect.x, rect, BODY - 1.0, ink.accent);
    }
    for (i, (rect, page)) in l.chips.iter().zip(SETTINGS_CHIPS).enumerate() {
        draw_chip(pm, *rect, marked(order.chip(i)), page, ink);
    }

    section_label(pm, l.device_label, t!("This device"), ink);
    device::draw_device(pm, l.device, input.hardware, ink);
}

/// The store's entry: a card in the accent's soft tint with the bag in a
/// cushion, mark!("Store") over a note, and an arrow that it leads somewhere.
fn draw_store_card(pm: &mut PixmapMut<'_>, rect: Rect, marked: bool, note: &str, ink: &Ink) {
    fill(pm, rect, ink.accent_soft, H.tile_radius);
    if marked {
        fill(pm, rect, ink.selected, H.tile_radius);
    }
    outline(pm, rect, ink.border, H.tile_radius, Controls::BORDER as f32);
    let side = H.store_cushion_size;
    let pad = (rect.height - side) / 2;
    let cushion = Rect {
        x: rect.x + pad,
        y: rect.y + pad,
        width: side,
        height: side,
    };
    fill(pm, cushion, ink.accent_soft, H.icon_box_radius);
    let icon = H.app_icon_size;
    draw_symbol(
        pm,
        Symbol::Store,
        cushion.x + (side - icon) / 2,
        cushion.y + (side - icon) / 2,
        icon,
        ink.accent,
    );
    let arrow = Controls::SYMBOL_SIZE as i32;
    let arrow_x = rect.x + rect.width - pad - arrow;
    draw_symbol(
        pm,
        Symbol::ArrowRight,
        arrow_x,
        rect.y + (rect.height - arrow) / 2,
        arrow,
        ink.accent,
    );
    let x = cushion.x + side + GAP;
    let half = Rect {
        y: cushion.y,
        height: side / 2,
        ..rect
    };
    text_at(pm, tr(STORE), x, half, BODY, ink.text);
    let note = truncate_to_fit(note, arrow_x - GAP - x, CAPTION);
    let lower = Rect {
        y: cushion.y + side / 2,
        ..half
    };
    text_at(pm, &note, x, lower, CAPTION, ink.dim);
}

/// A link and the room around it: its hover and keyboard mark, and where a
/// click hits it.
fn link_area(rect: Rect) -> Rect {
    let (x, y) = (SMALL_GAP * 2, SMALL_GAP);
    Rect {
        x: rect.x - x,
        y: rect.y - y,
        width: rect.width + 2 * x,
        height: rect.height + 2 * y,
    }
}

/// A settings entry: its symbol in the accent, then its name.
fn draw_chip(pm: &mut PixmapMut<'_>, rect: Rect, marked: bool, page: SettingsCategory, ink: &Ink) {
    fill(
        pm,
        rect,
        if marked { ink.selected } else { ink.fill },
        H.tile_radius,
    );
    outline(pm, rect, ink.border, H.tile_radius, Controls::BORDER as f32);
    let icon = Controls::SYMBOL_SIZE as i32;
    let symbol = crate::control_center::Page::Settings(page).icon();
    draw_symbol(
        pm,
        symbol,
        rect.x + GAP,
        rect.y + (rect.height - icon) / 2,
        icon,
        ink.accent,
    );
    let x = rect.x + GAP + icon + GAP;
    let label = truncate_to_fit(page.label(), rect.x + rect.width - GAP - x, BODY - 1.0);
    text_at(pm, &label, x, rect, BODY - 1.0, ink.text);
}

/// The group heading in the result list.
fn group_label(pm: &mut PixmapMut<'_>, rect: Rect, group: Group, ink: &Ink) {
    section_label(pm, rect, group.label(), ink);
}

#[path = "hub_view/device.rs"]
mod device;
#[path = "hub_view/order.rs"]
mod order;
pub(crate) use order::RestOrder;
pub(crate) use rows::draw_app_icon;
#[path = "hub_view/rows.rs"]
mod rows;
use rows::*;
#[path = "hub_view/search.rs"]
pub(crate) mod search;
#[cfg(test)]
mod tests;
