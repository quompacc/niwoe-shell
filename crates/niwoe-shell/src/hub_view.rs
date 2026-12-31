//! The Hub: a glass card in the middle of the screen, opening from the bar.
//! A search field, and below it the programs, the pinned ones, the files
//! used last and the session (`start_view`), or while searching the result
//! list. Both layouts of the desktop have this one.
use crate::glass_kit::{draw_symbol, fill, outline, section_label, text_at, Ink};
use crate::hub_state::{Group, ResultRow, Target};
use crate::wayland::WindowInfo;
use niwoe_i18n::t;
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
    pub windows: &'a [WindowInfo],
    pub apps: &'a [crate::launcher::DesktopApp],
    pub icons: &'a crate::icons::IconCache,
    pub selected: Option<usize>,
    pub hovered: Option<usize>,
    pub query: &'a str,
    pub results: &'a [ResultRow],
    /// The shortcuts the results point at, for their caps.
    pub shortcuts: &'a [crate::shortcuts::Shortcut],
    /// The list is the clipboard history.
    pub clipboard: Option<&'a crate::clipboard::History>,
    /// At rest; without it the result list is shown.
    pub start: Option<crate::start_view::Input<'a>>,
}

/// The search field on a card of this width.
pub(crate) fn search_field(width: u32) -> Rect {
    Rect {
        x: H.padding,
        y: H.padding,
        width: width as i32 - 2 * H.padding,
        height: H.search_height,
    }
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
    let ink = crate::glass_kit::ink(&theme, config);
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
    draw_search_field(&mut pm, search_field(width), input, &ink);
    match &input.start {
        Some(start) => crate::start_view::draw(&mut pm, (width, height), start, &ink),
        None => search::draw_results(&mut pm, width, height, input, &ink),
    }
    crate::glass_kit::copy_to_bgra(image.data(), canvas);
}

fn draw_search_field(pm: &mut PixmapMut<'_>, rect: Rect, input: &HubInput<'_>, ink: &Ink) {
    let hint = match input.start {
        Some(_) => t!("Super + Space"),
        None => "",
    };
    let placeholder = if input.clipboard.is_some() {
        t!("Search what you copied")
    } else {
        t!("Search apps, windows and settings")
    };
    crate::glass_kit::search_pill(pm, rect, ink, input.query, placeholder, hint);
}

/// The group heading in the result list.
fn group_label(pm: &mut PixmapMut<'_>, rect: Rect, group: Group, ink: &Ink) {
    section_label(pm, rect, group.label(), ink);
}

pub(crate) use rows::draw_app_icon;
#[path = "hub_view/rows.rs"]
mod rows;
use rows::*;
#[path = "hub_view/search.rs"]
pub(crate) mod search;
#[cfg(test)]
mod tests;
