//! Two little cards that only say something: the text OSD and the name of a
//! button in the bar.

use std::cell::RefCell;

use niwoe_config::ThemeConfig;

use crate::{
    popup_card::{draw_card_body, draw_kv_row, ROW_HEIGHT},
    Painter, TextRenderer,
};

/// Compact text OSD: a single centred key/value row. Reuses the volume OSD
/// surface to flash e.g. the active power profile ("Energieprofil → Standard").
pub fn draw_text_osd(
    painter: &mut Painter<'_>,
    font: &RefCell<Option<TextRenderer>>,
    theme: &ThemeConfig,
    key: &str,
    value: &str,
) {
    draw_card_body(painter, theme);
    let row_y = (crate::VOLUME_OSD_HEIGHT as i32 - ROW_HEIGHT) / 2;
    draw_kv_row(painter, font, theme, key, value, row_y);
}

/// The name of a taskbar button, in the middle of its little card.
pub fn draw_hint(
    painter: &mut Painter<'_>,
    font: &RefCell<Option<TextRenderer>>,
    theme: &ThemeConfig,
    label: &str,
    (width, height): (u32, u32),
) {
    draw_card_body(painter, theme);
    let pad = niwoe_tokens::Taskbar::DEFAULT.hint_padding;
    let baseline = height as i32 / 2 + 5;
    let room = width as i32 - 2 * pad;
    painter.text_clipped(font, label, pad, baseline, room, theme.colors.text);
}
