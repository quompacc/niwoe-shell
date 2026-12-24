//! A value between nothing and all of it, set by dragging.

use niwoe_tokens::{Controls, Form, QuickSettings};
use tiny_skia::PixmapMut;

use super::form::{control_fill, fill, line, sized, under_pointer};
use super::Widget;
use crate::effect::{symbol_icon, Symbol};
use crate::{paint_button_ground, paint_capsule, Rect, Theme, WidgetState, WidgetStyle};

const F: Form = Form::DEFAULT;

pub struct Slider {
    pub id: &'static str,
    /// In percent; `None` when it is not known.
    pub percent: Option<u8>,
    /// Without effect at the moment, like the volume while muted.
    pub quiet: bool,
}

/// Where the bar is in the slider's area: right of its number.
fn track(area: Rect) -> Rect {
    let knob = Controls::THUMB_SIZE;
    Rect {
        x: area.x + F.slider_value_width + knob / 2,
        width: (area.width - F.slider_value_width - knob).max(1),
        ..area
    }
}

impl Slider {
    /// The percentage at `x`, for a slider drawn in `area`.
    pub fn percent_at(area: Rect, x: i32) -> u8 {
        let track = track(area);
        let along = (x - track.x).clamp(0, track.width);
        ((along * 100 + track.width / 2) / track.width) as u8
    }
}

impl Widget for Slider {
    fn id(&self) -> Option<&'static str> {
        Some(self.id)
    }

    fn style(&self) -> WidgetStyle {
        sized(F.segments_width, F.segments_height)
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        let p = theme.palette;
        let percent = self.percent.map_or("–".into(), |percent| {
            niwoe_i18n::t!("{percent}%", percent = percent)
        });
        let number = Rect {
            width: F.slider_value_width - F.list_pad,
            ..area
        };
        line(canvas, &percent, number, 1.0, p.text_dim);
        let height = QuickSettings::DEFAULT.slider_height;
        let bar = Rect {
            y: area.y + (area.height - height) / 2,
            height,
            ..track(area)
        };
        paint_capsule(canvas, bar, p.control().rim);
        let share = bar.width * i32::from(self.percent.unwrap_or(0).min(100)) / 100;
        let (done, knob) = if self.quiet {
            (p.text_dim, p.text_dim)
        } else {
            (p.accent, p.text)
        };
        if share > 0 {
            paint_capsule(
                canvas,
                Rect {
                    width: share,
                    ..bar
                },
                done,
            );
        }
        let side = Controls::THUMB_SIZE;
        let at = Rect {
            x: bar.x + share - side / 2,
            y: area.y + (area.height - side) / 2,
            width: side,
            height: side,
        };
        paint_capsule(canvas, at, under_pointer(knob, state));
    }
}

/// How far something is: a bar as wide as its card's text.
#[derive(Clone, Copy)]
pub struct Meter {
    pub percent: u8,
    pub width: i32,
}

impl Meter {
    pub fn height(&self) -> i32 {
        QuickSettings::DEFAULT.slider_height + F.row_pad
    }
}

impl Widget for Meter {
    fn style(&self) -> WidgetStyle {
        sized(self.width, self.height())
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, _: WidgetState) {
        let p = theme.palette;
        let height = QuickSettings::DEFAULT.slider_height;
        let bar = Rect {
            x: area.x + F.row_pad,
            width: area.width - F.row_pad * 2,
            height,
            ..area
        };
        fill(canvas, bar, p.control().rim, height / 2);
        let share = bar.width * i32::from(self.percent.min(100)) / 100;
        if share > 0 {
            let done = Rect {
                width: share.max(height),
                ..bar
            };
            fill(canvas, done, p.accent, height / 2);
        }
    }
}

/// One symbol to choose among others side by side.
pub struct SymbolButton {
    pub id: &'static str,
    pub symbol: Symbol,
    pub chosen: bool,
}

impl Widget for SymbolButton {
    fn id(&self) -> Option<&'static str> {
        Some(self.id)
    }

    fn style(&self) -> WidgetStyle {
        sized(F.segments_height, F.segments_height)
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        let p = theme.palette;
        let skin = p.control();
        let (ground, rim, ink) = if self.chosen {
            (under_pointer(p.accent, state), skin.main_rim, p.on_accent())
        } else {
            (control_fill(skin, state), skin.rim, p.text)
        };
        paint_button_ground(canvas, area, theme.radius.md, ground, rim);
        let size = Controls::SYMBOL_SIZE;
        if let Some(icon) = symbol_icon(self.symbol, ink, size) {
            crate::effect::paint_icon(canvas, &icon, area, size);
        }
    }
}

/// Where a row is held to be dragged to another place in its list.
pub struct Grip {
    pub id: &'static str,
}

impl Widget for Grip {
    fn id(&self) -> Option<&'static str> {
        Some(self.id)
    }

    fn style(&self) -> WidgetStyle {
        sized(F.segments_height, F.segments_height)
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        let p = theme.palette;
        if state != WidgetState::Idle {
            fill(
                canvas,
                area,
                under_pointer(p.surface_raised(), state),
                theme.radius.md,
            );
        }
        let (width, height) = (Controls::THUMB_SIZE, Controls::BORDER);
        let step = Controls::FOCUS_INSET;
        for i in -1..2 {
            let bar = Rect {
                x: area.x + (area.width - width) / 2,
                y: area.y + (area.height - height) / 2 + i * step,
                width,
                height,
            };
            fill(canvas, bar, p.text_dim, height / 2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ends_of_the_bar_are_nothing_and_all_and_beyond_them_too() {
        let area = Rect {
            x: 100,
            y: 0,
            width: F.segments_width,
            height: F.segments_height,
        };
        let bar = track(area);
        assert_eq!(Slider::percent_at(area, bar.x), 0);
        assert_eq!(Slider::percent_at(area, bar.x + bar.width / 2), 50);
        assert_eq!(Slider::percent_at(area, bar.x + bar.width), 100);
        assert_eq!(Slider::percent_at(area, 0), 0);
        assert_eq!(Slider::percent_at(area, i32::MAX / 200), 100);
    }
}
