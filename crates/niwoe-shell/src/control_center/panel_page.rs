//! The Leiste page of the wide Hub: the same head and glass as the
//! settings pages, native module controls and a cached preview in product
//! text geometry.
use super::frame::{contains, draw_sidebar, fill, outline, paint_text_left_centered};
use super::panel_modules::{label, PanelUi, MODULES};
use niwoe_i18n::t;
use niwoe_tokens::{ControlCenter, Controls, Interaction, Radius, Spacing, Typography};
use niwoe_ui::{
    effect::{paint_text, truncate_to_fit},
    paint::Rect,
};
use tiny_skia::Pixmap;

const C: ControlCenter = ControlCenter::DEFAULT;
const S: Spacing = Spacing::DEFAULT;
use niwoe_ui::effect::{paint_focus, paint_text_pair, Symbol};

pub(crate) fn control(width: u32, height: u32, index: usize) -> Rect {
    let left = C.sidebar_width + C.outer_pad;
    let available = width as i32 - left - C.outer_pad;
    if index >= 12 {
        return Rect {
            x: width as i32
                - C.outer_pad
                - C.config_save_width
                - if index == 13 {
                    C.config_save_width + C.card_gap
                } else {
                    0
                },
            y: height as i32 - C.config_footer_height + C.card_gap,
            width: C.config_save_width,
            height: C.config_field_height,
        };
    }
    let row = index / 3;
    let col = index % 3;
    let main_width = available - C.config_action_width * 2 - C.card_gap * 2;
    Rect {
        x: left
            + match col {
                0 => 0,
                1 => main_width + C.card_gap,
                _ => main_width + C.config_action_width + C.card_gap * 2,
            },
        y: rows_y() + row as i32 * (C.panel_module_height + C.card_gap),
        width: if col == 0 {
            main_width
        } else {
            C.config_action_width
        },
        height: C.panel_module_height,
    }
}

pub(crate) fn enabled(state: &PanelUi, index: usize) -> bool {
    match index {
        0..=11 => {
            let position = state
                .draft
                .iter()
                .position(|module| *module == MODULES[index / 3]);
            match index % 3 {
                0 => true,
                1 => position.is_some_and(|p| p > 0),
                _ => position.is_some_and(|p| p + 1 < state.draft.len()),
            }
        }
        12 => state.ready,
        13 => true,
        _ => false,
    }
}

pub(crate) fn focus_order(state: &PanelUi) -> Vec<usize> {
    (0..14).filter(|index| enabled(state, *index)).collect()
}

/// "‹ Hub" acts like t!("Cancel"): the draft is dropped, the Hub returns.
pub(crate) fn hit(state: &PanelUi, x: i32, y: i32, width: u32, height: u32) -> Option<usize> {
    if contains(crate::glass_kit::page_back_rect(column(width)), x, y) {
        return Some(CANCEL);
    }
    focus_order(state)
        .into_iter()
        .find(|&i| contains(control(width, height, i), x, y))
}

const CANCEL: usize = 13;
const INTRO: &str =
    niwoe_i18n::mark!("Save applies the changes. Hub and clock always stay available.");

/// The page column right of the navigation, head included.
fn column(width: u32) -> Rect {
    Rect {
        x: C.sidebar_width,
        y: 0,
        width: width as i32 - C.sidebar_width,
        height: niwoe_tokens::Settings::DEFAULT.header_height,
    }
}

/// The first module row: below the head and one line of explanation.
fn rows_y() -> i32 {
    niwoe_tokens::Settings::DEFAULT.header_height + S.xl
}

fn preview_y() -> i32 {
    control(C.canvas_min_width, C.canvas_min_height, 9).y + C.panel_module_height + S.xxl * 2
}

/// `size` is the page's logical size; `pm` counts device pixels.
fn native_control(
    pm: &mut tiny_skia::PixmapMut<'_>,
    size: (u32, u32),
    state: &PanelUi,
    index: usize,
    text: &str,
    config: &niwoe_config::ThemeConfig,
) {
    super::frame::control(
        pm,
        control(size.0, size.1, index),
        text,
        super::frame::ControlState {
            enabled: enabled(state, index),
            focused: state.focus == index,
            primary: index == 12,
            ..Default::default()
        },
        config,
    );
}

fn draw_module(
    pm: &mut tiny_skia::PixmapMut<'_>,
    size: (u32, u32),
    state: &PanelUi,
    row: usize,
    config: &niwoe_config::ThemeConfig,
) {
    let p = crate::glass_kit::glass_theme(config).palette;
    let module = MODULES[row];
    let position = state.draft.iter().position(|entry| *entry == module);
    let index = row * 3;
    let area = control(size.0, size.1, index);
    fill(
        pm,
        area,
        if position.is_some() {
            Interaction::DEFAULT.selected_tint(p.surface)
        } else {
            p.surface
        },
        Radius::DEFAULT.sm,
    );
    outline(pm, area, p.border_control(), Controls::BORDER);
    let checkbox = Rect {
        x: area.x + S.sm,
        y: area.y + (area.height - S.lg) / 2,
        width: S.lg,
        height: S.lg,
    };
    fill(pm, checkbox, p.surface_alt, Radius::DEFAULT.sm);
    outline(pm, checkbox, p.border_control(), Controls::BORDER);
    if position.is_some() {
        super::frame::symbol(pm, checkbox, Symbol::Check, p.text);
    }
    let detail = match module {
        niwoe_config::panel_preferences::PanelModule::Tray => t!("Icons and menus of open apps"),
        niwoe_config::panel_preferences::PanelModule::Screenshot => t!("Take a screenshot"),
        niwoe_config::panel_preferences::PanelModule::Search => t!("Open Hub and search"),
        niwoe_config::panel_preferences::PanelModule::Status => {
            t!("Network, volume and battery if present")
        }
    };
    let detail = position.map_or_else(
        || t!("Hidden · {detail}", detail = detail),
        |p| {
            t!(
                "Position {number} · {detail}",
                number = p + 1,
                detail = detail
            )
        },
    );
    let x = checkbox.x + checkbox.width + S.sm;
    paint_text_pair(
        pm,
        Rect {
            x,
            width: area.width - (x - area.x) - S.sm,
            ..area
        },
        label(module),
        &detail,
        if enabled(state, index) {
            p.text
        } else {
            p.text_disabled()
        },
        p.text_dim,
    );
    if enabled(state, index) && state.focus == index {
        paint_focus(pm, area, p.border_focus(), Radius::DEFAULT.sm);
    }
    native_control(pm, size, state, index + 1, t!("Earlier"), config);
    native_control(pm, size, state, index + 2, t!("Later"), config);
}

pub(crate) fn draw(
    canvas: &mut [u8],
    width: u32,
    height: u32,
    state: &PanelUi,
    preview: Option<&Pixmap>,
    config: &niwoe_config::ThemeConfig,
) {
    let Some(mut image) = crate::render_scratch::pixmap(width, height) else {
        return;
    };
    let mut pm = image.as_mut();
    let theme = crate::glass_kit::glass_theme(config);
    let p = theme.palette;
    let ink = crate::glass_kit::Ink::new(&theme, config);
    super::frame::paint_card(&mut pm, width, height, config);
    draw_sidebar(&mut pm, height, crate::control_center::Page::Panel, config);
    let x = C.sidebar_width + C.outer_pad;
    let available = width as i32 - x - C.outer_pad;
    crate::glass_kit::page_head(
        &mut pm,
        column(width),
        (
            crate::control_center::place_line(crate::control_center::Page::Panel),
            t!("Panel"),
        ),
        ("", t!("Search settings")),
        &ink,
    );
    let back = crate::glass_kit::page_back_rect(column(width));
    crate::glass_kit::back_button(&mut pm, back, &ink, false);
    paint_text(
        &mut pm,
        &truncate_to_fit(
            niwoe_i18n::tr(INTRO),
            available,
            Typography::DEFAULT.caption_size as f32,
        ),
        x,
        rows_y() - S.md,
        Typography::DEFAULT.caption_size as f32,
        p.text_dim,
    );
    for row in 0..MODULES.len() {
        draw_module(&mut pm, (width, height), state, row, config);
    }
    let caption = if available as u32 > C.panel_preview_max_width {
        t!("PANEL PREVIEW · ACTUAL SIZE · SECTION")
    } else {
        t!("PANEL PREVIEW · ACTUAL SIZE")
    };
    paint_text(
        &mut pm,
        caption,
        x,
        preview_y() - S.md,
        Typography::DEFAULT.caption_size as f32,
        p.text_dim,
    );
    if let Some(preview) = preview {
        // The preview is a draw of the bar at this scale.
        pm.draw_pixmap(
            niwoe_ui::scale::px(x),
            niwoe_ui::scale::px(preview_y()),
            preview.as_ref(),
            &tiny_skia::PixmapPaint::default(),
            tiny_skia::Transform::identity(),
            None,
        );
    }
    paint_text(
        &mut pm,
        t!("CPU, GPU and sensor displays are not available yet."),
        x,
        preview_y() + crate::PANEL_SURFACE_HEIGHT as i32 + S.xl,
        Typography::DEFAULT.caption_size as f32,
        p.text_dim,
    );
    let footer = control(width, height, 13);
    let message = if !state.ready && state.message.is_empty() {
        t!("Loading panel settings …")
    } else if state.message.is_empty() {
        t!("Local draft · Cancel discards the changes.")
    } else {
        &state.message
    };
    paint_text_left_centered(
        &mut pm,
        &truncate_to_fit(
            message,
            footer.x - x - C.card_gap,
            Typography::DEFAULT.caption_size as f32,
        ),
        x,
        footer,
        Typography::DEFAULT.caption_size as f32,
        if state.failed { p.error } else { p.text_dim },
    );
    native_control(
        &mut pm,
        (width, height),
        state,
        12,
        t!("Save changes"),
        config,
    );
    native_control(&mut pm, (width, height), state, 13, t!("Cancel"), config);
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

#[cfg(test)]
#[path = "panel_page/tests.rs"]
mod tests;
