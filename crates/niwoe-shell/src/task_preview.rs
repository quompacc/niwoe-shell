//! The card over a program in the taskbar that shows its windows: a title
//! and a small picture each. The pictures come from the compositor, which
//! lays them on the card (`TaskPreview::pictures`).

use std::cell::RefCell;

use niwoe_config::{Color, ThemeConfig};
use niwoe_tokens::{Panel, Taskbar};
use niwoe_ui::effect::Symbol;

use crate::tasks::TaskWindow;
use crate::{Painter, Rect, TextRenderer};

const T: Taskbar = Taskbar::DEFAULT;
/// One window on the card.
const TILE_W: i32 = T.preview_width + 2 * T.preview_padding;
const TILE_H: i32 = T.preview_head + T.preview_height + T.preview_padding;
/// More rows would hide the desktop.
const MOST_ROWS: usize = 3;
const CLOSE_ICON: i32 = 16;

/// What is under the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Hit {
    pub(crate) window: usize,
    /// On the button that closes it.
    pub(crate) close: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TaskPreview {
    pub(crate) windows: Vec<TaskWindow>,
    columns: usize,
    /// The middle of the button it belongs to, and the width of the bar.
    pub(crate) middle: i32,
    pub(crate) bar: i32,
    pub(crate) hovered: Option<Hit>,
}

impl TaskPreview {
    /// As many windows as there is room for; the menu has them all.
    pub(crate) fn new(mut windows: Vec<TaskWindow>, middle: i32, bar: i32) -> Self {
        let room = ((bar - 2 * T.card_gap) / TILE_W).max(1) as usize;
        windows.truncate(room * MOST_ROWS);
        Self {
            columns: windows.len().clamp(1, room),
            windows,
            middle,
            bar,
            hovered: None,
        }
    }

    /// The card's.
    pub(crate) fn size(&self) -> (u32, u32) {
        let rows = self.windows.len().div_ceil(self.columns).max(1);
        (
            self.columns as u32 * TILE_W as u32,
            rows as u32 * TILE_H as u32,
        )
    }

    fn tile(&self, window: usize) -> Rect {
        Rect {
            x: (window % self.columns) as i32 * TILE_W,
            y: (window / self.columns) as i32 * TILE_H,
            w: TILE_W,
            h: TILE_H,
        }
    }

    /// Where the pictures belong on the card.
    pub(crate) fn pictures(&self) -> impl Iterator<Item = (&TaskWindow, Rect)> {
        self.windows.iter().enumerate().map(|(at, window)| {
            let tile = self.tile(at);
            let place = Rect {
                x: tile.x + T.preview_padding,
                y: tile.y + T.preview_head,
                w: T.preview_width,
                h: T.preview_height,
            };
            (window, place)
        })
    }

    pub(crate) fn hit(&self, x: f64, y: f64) -> Option<Hit> {
        let window = (0..self.windows.len()).find(|at| self.tile(*at).contains(x, y))?;
        let close = close_button(self.tile(window)).contains(x, y);
        Some(Hit { window, close })
    }
}

fn close_button(tile: Rect) -> Rect {
    let size = T.preview_close;
    Rect {
        x: tile.x + tile.w - T.preview_padding - size,
        y: tile.y + (T.preview_head - size) / 2,
        w: size,
        h: size,
    }
}

pub(crate) fn draw(
    painter: &mut Painter<'_>,
    font: &RefCell<Option<TextRenderer>>,
    theme: &ThemeConfig,
    preview: &TaskPreview,
) {
    crate::popup_card::draw_card_body(painter, theme);
    let text = theme.colors.text;
    let veil = Color {
        a: Panel::DEFAULT.hover_alpha,
        ..text
    };
    for (at, window) in preview.windows.iter().enumerate() {
        let tile = preview.tile(at);
        let button = close_button(tile);
        let hovered = preview.hovered.filter(|hit| hit.window == at);
        if let Some(hit) = hovered {
            painter.rect(tile, veil);
            if hit.close {
                painter.roundish_rect(button, veil);
            }
            let inset = (button.w - CLOSE_ICON) / 2;
            let (x, y) = (button.x + inset, button.y + inset);
            painter.symbol(Symbol::Close, x, y, text, CLOSE_ICON as u32);
        }
        let title = Some(window.title.trim()).filter(|title| !title.is_empty());
        let title = title.unwrap_or(niwoe_i18n::t!("Window"));
        let left = tile.x + T.preview_padding;
        let baseline = tile.y + T.preview_head / 2 + 5;
        let room = button.x - left - T.preview_padding;
        painter.text_clipped(font, title, left, baseline, room, text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn preview(windows: usize, bar: i32) -> TaskPreview {
        let window = |n: usize| TaskWindow {
            id: n.to_string(),
            title: String::new(),
        };
        TaskPreview::new((0..windows).map(window).collect(), bar / 2, bar)
    }

    #[test]
    fn the_card_stays_on_the_monitor_and_every_picture_on_the_card() {
        for bar in [800, 1280, 2560] {
            for windows in [1, 2, 5, 12, 100] {
                let card = preview(windows, bar);
                let (w, h) = card.size();
                assert!(w as i32 <= bar - 2 * T.card_gap, "{windows} on {bar}");
                assert!(card.pictures().count() >= windows.min(9));
                for (_, place) in card.pictures() {
                    assert!(place.x >= 0 && place.x + place.w <= w as i32);
                    assert!(place.y >= 0 && place.y + place.h <= h as i32);
                }
            }
        }
    }

    #[test]
    fn a_click_finds_its_window_and_the_button_that_closes_it() {
        let card = preview(2, 1920);
        let hit = |x, y| card.hit(x, y).map(|hit| (hit.window, hit.close));
        assert_eq!(hit(20.0, 100.0), Some((0, false)));
        assert_eq!(hit(f64::from(TILE_W) + 20.0, 100.0), Some((1, false)));
        let edge = f64::from(TILE_W - T.preview_padding);
        assert_eq!(hit(edge - 2.0, 18.0), Some((0, true)));
        assert_eq!(hit(-1.0, 18.0), None);
        assert_eq!(hit(f64::from(2 * TILE_W), 18.0), None);
    }
}
