//! Centered modal for the password of a Wi-Fi or the code of a Bluetooth
//! device. A layer surface exactly the modal size, centered by its anchor, so
//! everything is drawn at the origin. What it says is in `Prompt::words`; the
//! typed text lives in the shell's `wifi_modal`, a password is shown masked.
//! Enter or the right button says yes, Esc or the left one no.

use niwoe_config::{ThemeConfig, ThemeSurface};
use niwoe_i18n::t;
use niwoe_tokens::{Radius, Typography, WifiQuestion};
use niwoe_ui::{effect::paint_button_ground, paint::Rect};
use tiny_skia::Pixmap;

use crate::glass_kit;

const T: WifiQuestion = WifiQuestion::DEFAULT;
pub(crate) const MODAL_WIDTH: i32 = T.width;
pub(crate) const MODAL_HEIGHT: i32 = T.height;

/// Cap on rendered mask dots so a very long password never overflows the field.
const MAX_MASK_DOTS: usize = 28;

/// What the modal says.
pub(crate) struct Words<'a> {
    pub(crate) title: String,
    pub(crate) note: &'a str,
    pub(crate) field: Option<Field<'a>>,
    /// Without it there is only the other button, in the middle.
    pub(crate) yes: Option<&'a str>,
    pub(crate) no: &'a str,
}

pub(crate) enum Field<'a> {
    /// A password of so many characters.
    Hidden(usize),
    /// A code to read, large.
    Shown(&'a str),
    /// A code that is being typed.
    Typed(&'a str),
}

/// Which modal button the pointer is over / clicked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ModalButton {
    Connect,
    Cancel,
}

/// The two button rectangles, laid out side by side near the bottom. Cancel on
/// the left, Connect (accent) on the right — same arrangement as the consent
/// modal so the muscle memory carries over.
fn button_rects() -> (Rect, Rect) {
    // Together as wide as the field above them.
    let width = (MODAL_WIDTH - 2 * T.pad - T.gap) / 2;
    let y = MODAL_HEIGHT - T.pad - T.button_height;
    let cancel = Rect {
        x: T.pad,
        y,
        width,
        height: T.button_height,
    };
    let connect = Rect {
        x: T.pad + width + T.gap,
        y,
        width,
        height: T.button_height,
    };
    (cancel, connect)
}

/// The buttons there are: both, or "no" alone in the middle.
fn buttons(both: bool) -> (Rect, Option<Rect>) {
    let (cancel, connect) = button_rects();
    if both {
        return (cancel, Some(connect));
    }
    let x = (MODAL_WIDTH - cancel.width) / 2;
    (Rect { x, ..cancel }, None)
}

/// The password field rectangle (modal-local coordinates).
fn field_rect() -> Rect {
    Rect {
        x: T.pad,
        y: T.pad + T.title_height + T.note_height + T.gap / 2,
        width: MODAL_WIDTH - 2 * T.pad,
        height: T.field_height,
    }
}

/// Hit-test a pointer position (modal-local coordinates) against the buttons.
pub(crate) fn hit_button(px: f64, py: f64, both: bool) -> Option<ModalButton> {
    let (cancel, connect) = buttons(both);
    let inside = |r: &Rect| {
        px >= r.x as f64
            && px < (r.x + r.width) as f64
            && py >= r.y as f64
            && py < (r.y + r.height) as f64
    };
    if connect.as_ref().is_some_and(inside) {
        Some(ModalButton::Connect)
    } else if inside(&cancel) {
        Some(ModalButton::Cancel)
    } else {
        None
    }
}

/// Render the modal onto a BGRA `canvas` of MODAL_WIDTH x MODAL_HEIGHT.
pub(crate) fn draw_wifi_password_modal(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    words: &Words<'_>,
    hovered: Option<ModalButton>,
    theme_config: &ThemeConfig,
) {
    let Some(mut pixmap) = Pixmap::new(
        niwoe_ui::scale::len(canvas_w),
        niwoe_ui::scale::len(canvas_h),
    ) else {
        return;
    };
    let pm = &mut pixmap.as_mut();
    let ink = glass_kit::ink(&glass_kit::glass_theme(theme_config), theme_config);
    let modal = ThemeSurface::Modal;
    let radius = crate::ui::tokens::surface_radius_from_config(theme_config, modal);
    let area = |x: i32, y: i32, width: i32, height: i32| Rect {
        x,
        y,
        width,
        height,
    };
    let all = area(0, 0, T.width, T.height);
    crate::glass_card::paint_glass(pm, all, radius, theme_config, modal);

    let (title, body) = (
        Typography::DEFAULT.title_size as f32,
        Typography::DEFAULT.body_size as f32,
    );
    let room = T.width - 2 * T.pad;
    let line = area(T.pad, T.pad, room, T.title_height);
    let head = niwoe_ui::effect::truncate_to_fit(&words.title, room, title);
    glass_kit::text_at(pm, &head, T.pad, line, title, ink.text);
    let line = area(T.pad, T.pad + T.title_height, room, T.note_height);
    let note = niwoe_ui::effect::truncate_to_fit(words.note, room, body);
    glass_kit::text_at(pm, &note, T.pad, line, body, ink.dim);

    let corner = Radius::DEFAULT.md;
    if let Some(field) = &words.field {
        let at = field_rect();
        paint_button_ground(pm, at, corner, ink.fill, ink.border);
        let dots;
        let (text, size, color) = match *field {
            Field::Hidden(0) => (t!("Password"), body, ink.dim),
            Field::Hidden(count) => {
                dots = "\u{25cf}".repeat(count.min(MAX_MASK_DOTS));
                (dots.as_str(), body, ink.text)
            }
            Field::Typed("") => (t!("Code"), body, ink.dim),
            Field::Typed(code) => (code, body, ink.text),
            Field::Shown(code) => (code, title, ink.text),
        };
        glass_kit::text_at(pm, text, at.x + T.gap, at, size, color);
    }

    let (cancel, connect) = buttons(words.yes.is_some());
    let no = (
        cancel,
        ModalButton::Cancel,
        words.no,
        ink.control,
        ink.rim,
        ink.text,
    );
    let yes = connect.zip(words.yes).map(|(rect, label)| {
        let accent = ink.accent;
        (
            rect,
            ModalButton::Connect,
            label,
            accent,
            accent,
            ink.on_accent,
        )
    });
    for (rect, which, label, ground, rim, color) in std::iter::once(no).chain(yes) {
        let corner = niwoe_tokens::Controls::pill(rect.height);
        paint_button_ground(pm, rect, corner, ground, rim);
        if hovered == Some(which) {
            glass_kit::fill(pm, rect, ink.fill, corner);
        }
        let (width, _) = niwoe_ui::effect::measure_text(label, body);
        let x = rect.x + (rect.width - width) / 2;
        glass_kit::text_at(pm, label, x, rect, body, color);
    }
    glass_kit::copy_to_bgra(pixmap.data(), canvas);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_button_distinguishes_connect_and_cancel() {
        let (cancel, connect) = button_rects();
        let cc = (
            (cancel.x + cancel.width / 2) as f64,
            (cancel.y + cancel.height / 2) as f64,
        );
        let nc = (
            (connect.x + connect.width / 2) as f64,
            (connect.y + connect.height / 2) as f64,
        );
        assert_eq!(hit_button(cc.0, cc.1, true), Some(ModalButton::Cancel));
        assert_eq!(hit_button(nc.0, nc.1, true), Some(ModalButton::Connect));
    }

    #[test]
    fn hit_button_misses_outside_buttons() {
        // One button alone: in the middle, where otherwise the gap is.
        let (alone, none) = buttons(false);
        let y = (alone.y + alone.height / 2) as f64;
        let middle = (MODAL_WIDTH / 2) as f64;
        assert_eq!(hit_button(middle, y, false), Some(ModalButton::Cancel));
        assert!(none.is_none() && hit_button((T.pad + 10) as f64, y, false).is_none());
        // Title area is not a button.
        assert_eq!(hit_button((MODAL_WIDTH / 2) as f64, 10.0, true), None);
        // Gap between the two buttons.
        let (cancel, _connect) = button_rects();
        let gap_x = (cancel.x + cancel.width + T.gap / 2) as f64;
        let gap_y = (cancel.y + cancel.height / 2) as f64;
        assert_eq!(hit_button(gap_x, gap_y, true), None);
    }

    #[test]
    fn buttons_and_field_lie_within_the_modal() {
        let (cancel, connect) = button_rects();
        assert!(cancel.x >= 0 && connect.x + connect.width <= MODAL_WIDTH);
        assert!(connect.y + connect.height <= MODAL_HEIGHT);
        assert!(cancel.x < connect.x); // Cancel left of Connect.
        let field = field_rect();
        assert!(field.x >= 0 && field.x + field.width <= MODAL_WIDTH);
        assert!(field.y + field.height < cancel.y); // field above the buttons
    }

    #[test]
    fn draw_does_not_panic_for_empty_and_long_input() {
        let w = MODAL_WIDTH as u32;
        let h = MODAL_HEIGHT as u32;
        let mut canvas = vec![0u8; (w * h * 4) as usize];
        let theme = ThemeConfig::default();
        let long = "A very very long name that should be truncated cleanly ".repeat(3);
        for field in [
            None,
            Some(Field::Hidden(0)),
            Some(Field::Hidden(200)),
            Some(Field::Shown("123 456")),
            Some(Field::Typed("")),
            Some(Field::Typed("0123456789abcdef")),
        ] {
            let words = Words {
                title: long.clone(),
                note: &long,
                yes: field.as_ref().map(|_| "Yes"),
                field,
                no: "No",
            };
            let hover = Some(ModalButton::Connect);
            draw_wifi_password_modal(&mut canvas, w, h, &words, hover, &theme);
        }
    }
}
