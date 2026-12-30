//! Centered modal for entering a Wi-Fi password. Mirrors the screenshot
//! consent modal (`screenshot_consent.rs`): a layer surface exactly the modal
//! size, centered by its anchor, so everything is drawn at the origin. The
//! shell opens it when the user picks a secured network (from the network tray
//! popup or the Settings network page); the typed password lives in
//! `wifi_password_input` and is shown masked. Enter / t!("Connect") connects,
//! Esc / t!("Cancel") cancels.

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
    let total = T.button_width * 2 + T.gap;
    let left_x = (MODAL_WIDTH - total) / 2;
    let y = MODAL_HEIGHT - T.pad - T.button_height;
    let cancel = Rect {
        x: left_x,
        y,
        width: T.button_width,
        height: T.button_height,
    };
    let connect = Rect {
        x: left_x + T.button_width + T.gap,
        y,
        width: T.button_width,
        height: T.button_height,
    };
    (cancel, connect)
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
pub(crate) fn hit_button(px: f64, py: f64) -> Option<ModalButton> {
    let (cancel, connect) = button_rects();
    let inside = |r: &Rect| {
        px >= r.x as f64
            && px < (r.x + r.width) as f64
            && py >= r.y as f64
            && py < (r.y + r.height) as f64
    };
    if inside(&connect) {
        Some(ModalButton::Connect)
    } else if inside(&cancel) {
        Some(ModalButton::Cancel)
    } else {
        None
    }
}

/// Render the modal onto a BGRA `canvas` of MODAL_WIDTH x MODAL_HEIGHT.
/// `ssid` is the network being joined; `password_len` drives the mask dots.
pub(crate) fn draw_wifi_password_modal(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    ssid: &str,
    password_len: usize,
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
    glass_kit::text_at(pm, t!("Connect to Wi-Fi"), T.pad, line, title, ink.text);
    let line = area(T.pad, T.pad + T.title_height, room, T.note_height);
    let who = niwoe_ui::effect::truncate_to_fit(ssid.trim(), room, body);
    glass_kit::text_at(pm, &who, T.pad, line, body, ink.dim);

    // The field: masked dots, or what belongs in it.
    let field = field_rect();
    let corner = Radius::DEFAULT.md;
    paint_button_ground(pm, field, corner, ink.fill, ink.border);
    let dots = "\u{25cf}".repeat(password_len.min(MAX_MASK_DOTS));
    let (text, color) = match password_len {
        0 => (t!("Password"), ink.dim),
        _ => (dots.as_str(), ink.text),
    };
    glass_kit::text_at(pm, text, field.x + T.gap, field, body, color);

    let (cancel, connect) = button_rects();
    let buttons = [
        (
            cancel,
            ModalButton::Cancel,
            t!("Cancel"),
            ink.control,
            ink.rim,
            ink.text,
        ),
        (
            connect,
            ModalButton::Connect,
            t!("Connect"),
            ink.accent,
            ink.accent,
            ink.on_accent,
        ),
    ];
    for (rect, which, label, ground, rim, color) in buttons {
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
        assert_eq!(hit_button(cc.0, cc.1), Some(ModalButton::Cancel));
        assert_eq!(hit_button(nc.0, nc.1), Some(ModalButton::Connect));
    }

    #[test]
    fn hit_button_misses_outside_buttons() {
        // Title area is not a button.
        assert_eq!(hit_button((MODAL_WIDTH / 2) as f64, 10.0), None);
        // Gap between the two buttons.
        let (cancel, _connect) = button_rects();
        let gap_x = (cancel.x + cancel.width + T.gap / 2) as f64;
        let gap_y = (cancel.y + cancel.height / 2) as f64;
        assert_eq!(hit_button(gap_x, gap_y), None);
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
        draw_wifi_password_modal(&mut canvas, w, h, "MyHomeNet", 0, None, &theme);
        draw_wifi_password_modal(
            &mut canvas,
            w,
            h,
            "A very very long network name that should be truncated cleanly",
            200,
            Some(ModalButton::Connect),
            &theme,
        );
    }
}
