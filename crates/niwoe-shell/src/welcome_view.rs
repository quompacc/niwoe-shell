//! The question of the very first login: the floating bar or the taskbar?
//! Drawing and hit-testing share one layout.

use niwoe_config::DesktopLayout;
use niwoe_i18n::t;
use niwoe_tokens::{Controls, Typography, Welcome as Size};
use niwoe_ui::{
    effect::{measure_text, paint_strong, truncate_to_fit, ui_line_metrics},
    paint::Rect,
};
use tiny_skia::PixmapMut;

use crate::glass_kit::{fill, outline, text_at, Ink};

const S: Size = Size::DEFAULT;
const RADIUS: i32 = niwoe_tokens::Hub::DEFAULT.tile_radius;
const SMALL: f32 = Typography::DEFAULT.body_size as f32;
const NAME: f32 = Typography::DEFAULT.title_size as f32;
const TITLE: f32 = Typography::DEFAULT.display_size as f32;

/// What can be pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Spot {
    Layout(DesktopLayout),
    Done,
}

/// The two that are asked for; free windows are a switch in the settings.
pub(crate) const CHOICES: [DesktopLayout; 2] = [DesktopLayout::Floating, DesktopLayout::Compact];

fn tile(index: usize) -> Rect {
    let width = (S.width - 2 * S.padding - S.tile_gap) / 2;
    Rect {
        x: S.padding + index as i32 * (width + S.tile_gap),
        y: S.padding + S.title_height + S.line_height + S.gap,
        width,
        height: S.picture_height + 3 * S.tile_padding + 2 * S.line_height,
    }
}

fn button() -> Rect {
    Rect {
        x: S.width - S.padding - S.button_width,
        y: S.height - S.padding - S.button_height,
        width: S.button_width,
        height: S.button_height,
    }
}

pub(crate) fn hit(x: i32, y: i32) -> Option<Spot> {
    let inside = |r: Rect| x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height;
    if inside(button()) {
        return Some(Spot::Done);
    }
    let index = (0..CHOICES.len()).find(|&index| inside(tile(index)))?;
    Some(Spot::Layout(CHOICES[index]))
}

pub(crate) fn draw(
    canvas: &mut [u8],
    (width, height): (u32, u32),
    hovered: Option<Spot>,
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
    let surface = niwoe_config::ThemeSurface::Launcher;
    let radius = crate::ui::tokens::surface_radius_from_config(config, surface);
    let area = Rect {
        x: 0,
        y: 0,
        width: width as i32,
        height: height as i32,
    };
    crate::glass_card::paint_glass(&mut pm, area, radius, config, surface);

    let title = Rect {
        x: S.padding,
        y: S.padding,
        width: S.width - 2 * S.padding,
        height: S.title_height,
    };
    strong_at(
        &mut pm,
        t!("How should your desktop look?"),
        title,
        TITLE,
        ink.text,
    );
    let note = Rect {
        y: title.y + title.height,
        height: S.line_height,
        ..title
    };
    let text = t!("Both can do the same. A click changes it at once.");
    text_at(&mut pm, text, note.x, note, SMALL, ink.dim);

    let now = crate::bar_place::compact();
    for (index, layout) in CHOICES.into_iter().enumerate() {
        let state = TileState {
            chosen: layout.is_compact() == now,
            hovered: hovered == Some(Spot::Layout(layout)),
        };
        draw_tile(&mut pm, tile(index), layout, state, &ink);
    }

    let button = button();
    let accent = theme.palette.accent;
    fill(&mut pm, button, accent, RADIUS);
    if hovered == Some(Spot::Done) {
        fill(&mut pm, button, ink.selected, RADIUS);
    }
    let label = t!("Let's go");
    let x = button.x + (button.width - measure_text(label, SMALL).0) / 2;
    text_at(&mut pm, label, x, button, SMALL, theme.palette.on_accent());
    let hint = t!("You can change this at any time: Settings, page “Desktop”.");
    let hint = truncate_to_fit(hint, button.x - S.gap - S.padding, SMALL);
    text_at(&mut pm, &hint, S.padding, button, SMALL, ink.dim);
    crate::glass_kit::copy_to_bgra(image.data(), canvas);
}

struct TileState {
    chosen: bool,
    hovered: bool,
}

fn draw_tile(
    pm: &mut PixmapMut<'_>,
    rect: Rect,
    layout: DesktopLayout,
    state: TileState,
    ink: &Ink,
) {
    let radius = RADIUS;
    let back = match (state.chosen, state.hovered) {
        (true, _) => ink.accent_soft,
        (false, true) => ink.selected,
        (false, false) => ink.control,
    };
    fill(pm, rect, back, radius);
    let (rim, line) = if state.chosen {
        (ink.accent, Controls::FOCUS_WIDTH)
    } else {
        (ink.rim, Controls::BORDER)
    };
    outline(pm, rect, rim, radius, line as f32);

    let picture = Rect {
        x: rect.x + S.tile_padding,
        y: rect.y + S.tile_padding,
        width: rect.width - 2 * S.tile_padding,
        height: S.picture_height,
    };
    draw_desktop(pm, picture, layout, ink);

    let name = Rect {
        y: picture.y + picture.height + S.tile_padding,
        height: S.line_height,
        ..picture
    };
    let (label, like, note) = if layout.is_compact() {
        (
            t!("Compact"),
            t!("Familiar from Windows"),
            t!("Taskbar at the bottom, windows close together"),
        )
    } else {
        (
            t!("Floating"),
            t!("Familiar from the Mac"),
            t!("Bar at the top, room around the windows"),
        )
    };
    strong_at(pm, label, name, NAME, ink.text);
    let x = name.x + name.width - measure_text(like, SMALL).0;
    text_at(pm, like, x, name, SMALL, ink.dim);
    let line = Rect {
        y: name.y + name.height,
        ..name
    };
    let note = truncate_to_fit(note, line.width, SMALL);
    text_at(pm, &note, line.x, line, SMALL, ink.dim);
}

/// A small desktop: its bar and two windows.
fn draw_desktop(pm: &mut PixmapMut<'_>, area: Rect, layout: DesktopLayout, ink: &Ink) {
    let compact = layout.is_compact();
    let round = RADIUS / 2;
    fill(pm, area, ink.fill, round);
    outline(pm, area, ink.border, round, Controls::BORDER as f32);
    let (inset, bar, dot) = (S.picture_inset, S.picture_bar, S.picture_dot);
    let dots = |pm: &mut PixmapMut<'_>, x: i32, y: i32, count: i32| {
        for index in 0..count {
            let spot = Rect {
                x: x + index * 2 * dot,
                y: y + (bar - dot) / 2,
                width: dot,
                height: dot,
            };
            let color = if index == 0 { ink.accent } else { ink.dim };
            fill(pm, spot, color, dot / 2);
        }
    };
    let (windows, gap, corner) = if compact {
        let strip = Rect {
            y: area.y + area.height - bar,
            height: bar,
            ..area
        };
        fill(pm, strip, ink.selected, 0);
        dots(pm, strip.x + inset, strip.y, 5);
        let rest = Rect {
            height: area.height - bar,
            ..area
        };
        (rest, Controls::BORDER, 0)
    } else {
        let island = area.width / 5;
        let y = area.y + inset;
        for x in [
            area.x + inset,
            area.x + (area.width - island) / 2,
            area.x + area.width - inset - island,
        ] {
            let rect = Rect {
                x,
                y,
                width: island,
                height: bar,
            };
            fill(pm, rect, ink.selected, bar / 2);
        }
        dots(pm, area.x + 2 * inset, y, 3);
        let top = 2 * inset + bar;
        let rest = Rect {
            x: area.x + inset,
            y: area.y + top,
            width: area.width - 2 * inset,
            height: area.height - top - inset,
        };
        (rest, inset, round)
    };
    let width = (windows.width - gap) / 2;
    for index in 0..2 {
        let window = Rect {
            x: windows.x + index * (width + gap),
            width,
            ..windows
        };
        fill(pm, window, ink.control, corner);
        outline(pm, window, ink.rim, corner, Controls::BORDER as f32);
    }
}

/// Strong text, vertically centred in `rect`.
fn strong_at(
    pm: &mut PixmapMut<'_>,
    text: &str,
    rect: Rect,
    size: f32,
    color: niwoe_ui::style::Color,
) {
    let (ascent, descent) = ui_line_metrics(size);
    let baseline = (rect.y as f32 + (rect.height as f32 + ascent + descent) / 2.0).round();
    paint_strong(pm, text, rect.x, baseline as i32, size, color);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_lies_on_the_card_and_is_hit_where_it_is() {
        let (first, second, button) = (tile(0), tile(1), button());
        assert_eq!(first.x + first.width + S.tile_gap, second.x);
        assert_eq!(second.x + second.width, S.width - S.padding);
        assert!(first.y + first.height + S.gap <= button.y);
        let middle = |r: Rect| (r.x + r.width / 2, r.y + r.height / 2);
        let at = |r: Rect| hit(middle(r).0, middle(r).1);
        assert_eq!(at(first), Some(Spot::Layout(DesktopLayout::Floating)));
        assert_eq!(at(second), Some(Spot::Layout(DesktopLayout::Compact)));
        assert_eq!(at(button), Some(Spot::Done));
        assert_eq!(hit(2, 2), None);
    }
}
