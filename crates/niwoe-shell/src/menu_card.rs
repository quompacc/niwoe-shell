//! The one way the shell draws a menu: on the desktop, on a program of the
//! Hub and on the bar. A row's sign and text stand in its middle, the lit
//! row keeps the same distance to every rim, and the width follows the text.

use niwoe_config::{ThemeConfig, ThemeSurface};
use niwoe_tokens::{spacing::ContextMenu as T, Files, Radius, Spacing, Typography};
use niwoe_ui::effect::{measure_text, truncate_to_fit, Symbol};
use niwoe_ui::paint::Rect;
use tiny_skia::Pixmap;

use crate::glass_kit::{draw_symbol, fill, text_at};
use crate::ui::tokens::{palette_from_config, surface_radius_from_config};

const ICON: i32 = Files::DEFAULT.icon as i32;
const ICON_GAP: i32 = Spacing::DEFAULT.md;
const TEXT: f32 = Typography::DEFAULT.body_size as f32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Line<'a> {
    /// What the menu belongs to.
    Title(&'a str),
    Row(Row<'a>),
    Rule,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Row<'a> {
    pub(crate) label: &'a str,
    pub(crate) icon: Option<Symbol>,
    pub(crate) enabled: bool,
    /// How deep it lies under the rows before it.
    pub(crate) depth: i32,
    /// It opens another menu: an arrow at its end.
    pub(crate) more: bool,
}

impl<'a> Row<'a> {
    pub(crate) fn new(icon: Option<Symbol>, label: &'a str) -> Self {
        Row {
            label,
            icon,
            enabled: true,
            depth: 0,
            more: false,
        }
    }
}

/// Where every line lies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Plan {
    pub(crate) width: i32,
    pub(crate) height: i32,
    rects: Vec<Rect>,
    /// Where the text starts, beside the signs if there are any.
    text: i32,
}

/// As wide as the longest text, or `width`. Lines that end below `room` are
/// left out.
pub(crate) fn plan(lines: &[Line<'_>], width: Option<i32>, room: i32) -> Plan {
    let signs = lines
        .iter()
        .any(|line| matches!(line, Line::Row(row) if row.icon.is_some()));
    let text = T::HORIZONTAL_PAD + if signs { ICON + ICON_GAP } else { 0 };
    let wanted = lines.iter().map(|line| match line {
        Line::Title(title) => 2 * T::HORIZONTAL_PAD + measure_text(title, TEXT).0,
        Line::Row(row) => {
            let more = if row.more { ICON_GAP + ICON } else { 0 };
            let label = measure_text(row.label, TEXT).0;
            text + row.depth * T::INDENT + label + more + T::HORIZONTAL_PAD
        }
        Line::Rule => 0,
    });
    let fitting = wanted.max().unwrap_or(0).clamp(T::LEAST, T::MOST);
    let width = width.unwrap_or(fitting);
    let mut y = T::VERTICAL_PAD;
    let mut rects = Vec::new();
    for line in lines {
        let height = match line {
            Line::Rule => T::RULE,
            _ => T::ROW_HEIGHT,
        };
        if y + height + T::VERTICAL_PAD > room {
            break;
        }
        rects.push(Rect {
            x: T::VERTICAL_PAD,
            y,
            width: width - 2 * T::VERTICAL_PAD,
            height,
        });
        y += height;
    }
    Plan {
        width,
        height: y + T::VERTICAL_PAD,
        rects,
        text,
    }
}

/// The place of a menu opened at `at`: up instead of down where the room
/// below is short, and never outside.
pub(crate) fn within(at: (i32, i32), size: (i32, i32), room: (i32, i32)) -> (i32, i32) {
    let x = at.0.min(room.0 - size.0).max(0);
    let y = match at.1 + size.1 > room.1 {
        true => (at.1 - size.1).max(0),
        false => at.1,
    };
    (x, y)
}

impl Plan {
    /// The line at a place in the menu that can be chosen.
    pub(crate) fn hit(&self, lines: &[Line<'_>], x: f64, y: f64) -> Option<usize> {
        let at = self.rects.iter().position(|r| {
            let inside =
                |v: f64, from: i32, long: i32| v >= f64::from(from) && v < f64::from(from + long);
            inside(x, r.x, r.width) && inside(y, r.y, r.height)
        })?;
        matches!(lines.get(at), Some(Line::Row(row)) if row.enabled).then_some(at)
    }

    /// The menu drawn, with the line `lit`.
    pub(crate) fn paint(
        &self,
        lines: &[Line<'_>],
        lit: Option<usize>,
        theme: &ThemeConfig,
        ground: Ground,
    ) -> Option<Pixmap> {
        let len = |v: i32| niwoe_ui::scale::len(v.max(1) as u32);
        let mut pixmap = Pixmap::new(len(self.width), len(self.height))?;
        let pm = &mut pixmap.as_mut();
        let p = palette_from_config(theme);
        let area = Rect {
            x: 0,
            y: 0,
            width: self.width,
            height: self.height,
        };
        let surface = ThemeSurface::Popup;
        let radius = surface_radius_from_config(theme, surface);
        if ground == Ground::Card {
            crate::glass_card::paint_solid(pm, area, radius, theme);
        }
        crate::glass_card::paint_glass(pm, area, radius, theme, surface);
        let right = self.width - T::HORIZONTAL_PAD;
        for (i, (line, rect)) in lines.iter().zip(&self.rects).enumerate() {
            match line {
                Line::Rule => {
                    let rule = Rect {
                        x: T::HORIZONTAL_PAD,
                        y: rect.y + rect.height / 2,
                        width: right - T::HORIZONTAL_PAD,
                        height: 1,
                    };
                    fill(pm, rule, niwoe_tokens::FileDialog::selected(p), 0);
                }
                Line::Title(title) => {
                    let title = truncate_to_fit(title, right - T::HORIZONTAL_PAD, TEXT);
                    text_at(pm, &title, T::HORIZONTAL_PAD, *rect, TEXT, p.text_dim);
                }
                Line::Row(row) => {
                    if let Some(color) = p.state_fill(false, lit == Some(i), false) {
                        fill(pm, *rect, color, Radius::DEFAULT.md);
                    }
                    let sign_y = rect.y + (rect.height - ICON) / 2;
                    let indent = row.depth * T::INDENT;
                    if let Some(icon) = row.icon {
                        let x = T::HORIZONTAL_PAD + indent;
                        draw_symbol(pm, icon, x, sign_y, ICON, p.text_dim);
                    }
                    let mut end = right;
                    if row.more {
                        end -= ICON;
                        draw_symbol(pm, Symbol::ChevronRight, end, sign_y, ICON, p.text_dim);
                        end -= ICON_GAP;
                    }
                    let x = self.text + indent;
                    let label = truncate_to_fit(row.label, end - x, TEXT);
                    let color = if row.enabled { p.text } else { p.text_dim };
                    text_at(pm, &label, x, *rect, TEXT, color);
                }
            }
        }
        Some(pixmap)
    }
}

/// What a menu lies on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ground {
    /// The blurred picture.
    Glass,
    /// Another card.
    Card,
}

#[cfg(test)]
#[path = "menu_card_tests.rs"]
mod tests;
