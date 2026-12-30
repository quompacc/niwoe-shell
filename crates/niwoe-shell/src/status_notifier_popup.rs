use std::cell::RefCell;

use niwoe_config::ThemeConfig;

use crate::{status_notifier::DbusMenuEntry, Painter, Rect, TextRenderer};

const T: niwoe_tokens::TrayMenu = niwoe_tokens::TrayMenu::DEFAULT;
pub const SNI_MENU_WIDTH: u32 = T.width as u32;
pub const ROW_H: i32 = T.row_height;
const PAD_X: i32 = T.pad_x;
const LINE: i32 = niwoe_tokens::Controls::BORDER;
const BODY_TOP: i32 = T.title_top + T.title_height + LINE + T.body_pad;

pub fn menu_height(row_count: usize) -> u32 {
    let h = BODY_TOP + row_count as i32 * ROW_H + T.body_pad;
    h.clamp(T.min_height, T.max_height) as u32
}

pub fn visible_row_capacity(height: u32) -> usize {
    let available = height as i32 - BODY_TOP - T.body_pad;
    (available.max(0) / ROW_H) as usize
}

pub fn hit_item(entries: &[DbusMenuEntry], height: u32, x: f64, y: f64) -> Option<i32> {
    if x < 0.0 || x >= SNI_MENU_WIDTH as f64 || y < 0.0 || y >= height as f64 {
        return None;
    }
    let row = ((y as i32 - BODY_TOP) / ROW_H) as usize;
    if (y as i32) < BODY_TOP || row >= visible_row_capacity(height) {
        return None;
    }
    entries
        .iter()
        .take(visible_row_capacity(height))
        .nth(row)
        .filter(|entry| !entry.separator && entry.enabled)
        .map(|entry| entry.id)
}

pub fn draw_status_notifier_menu(
    painter: &mut Painter<'_>,
    font: &RefCell<Option<TextRenderer>>,
    theme: &ThemeConfig,
    title: &str,
    entries: &[DbusMenuEntry],
    hovered: Option<i32>,
    height: u32,
) {
    let colors = &theme.colors;
    let width = SNI_MENU_WIDTH as i32;
    let p = crate::ui::tokens::palette_from_config(theme);
    let line = niwoe_tokens::FileDialog::selected(p);
    crate::popup_card::draw_card_body(painter, theme);
    let title_text = match title.trim() {
        "" => "Tray",
        _ => title,
    };
    painter.text_clipped(
        font,
        title_text,
        PAD_X,
        T.title_top + 16,
        width - 2 * PAD_X,
        colors.accent,
    );
    let rule = |y: i32| Rect {
        x: PAD_X,
        y,
        w: width - 2 * PAD_X,
        h: LINE,
    };
    painter.over(rule(T.title_top + T.title_height), line);

    let mut y = BODY_TOP;
    let max_rows = visible_row_capacity(height);
    for entry in entries.iter().take(max_rows) {
        if entry.separator {
            painter.over(rule(y + ROW_H / 2), line);
            y += ROW_H;
            continue;
        }
        if entry.enabled && hovered == Some(entry.id) {
            let row = Rect {
                x: LINE,
                y,
                w: width - 2 * LINE,
                h: ROW_H,
            };
            painter.over(row, niwoe_tokens::FileDialog::fill(p));
        }
        let indent = (entry.depth as i32).min(3) * T.indent;
        let label = if entry.label.trim().is_empty() {
            niwoe_i18n::t!("Untitled")
        } else {
            entry.label.as_str()
        };
        let color = if entry.enabled {
            colors.text
        } else {
            crate::ui::tokens::glass_dim_from_config(theme)
        };
        painter.text_clipped(
            font,
            label,
            PAD_X + indent,
            y + 18,
            width - 2 * PAD_X - indent,
            color,
        );
        y += ROW_H;
    }

    if entries.len() > max_rows {
        painter.text_clipped(
            font,
            "...",
            PAD_X,
            height as i32 - T.body_pad,
            width - 2 * PAD_X,
            crate::ui::tokens::glass_dim_from_config(theme),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: i32, label: &str, enabled: bool, separator: bool) -> DbusMenuEntry {
        DbusMenuEntry {
            id,
            label: label.to_string(),
            enabled,
            separator,
            depth: 0,
        }
    }

    #[test]
    fn menu_height_grows_with_rows() {
        assert!(menu_height(5) > menu_height(1));
        assert!(menu_height(50) <= T.max_height as u32);
    }

    #[test]
    fn hit_item_returns_enabled_row_id() {
        let entries = vec![entry(1, "Open", true, false), entry(2, "Off", false, false)];
        let h = menu_height(entries.len());
        assert_eq!(hit_item(&entries, h, 10.0, 48.0), Some(1));
        assert_eq!(hit_item(&entries, h, 10.0, 76.0), None);
    }

    #[test]
    fn hit_item_ignores_separators() {
        let entries = vec![entry(1, "Open", true, false), entry(2, "", true, true)];
        let h = menu_height(entries.len());
        assert_eq!(hit_item(&entries, h, 10.0, 76.0), None);
    }
}
