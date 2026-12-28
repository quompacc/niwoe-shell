use crate::control_center::Area;
use niwoe_i18n::t;
use std::hash::{Hash, Hasher};

use smithay_client_toolkit::shell::WaylandSurface;
use tracing::{debug, info, warn};
use wayland_client::QueueHandle;

use crate::{
    audio_popup, buffer, panel, status_notifier_popup, workspaces, Painter, Rect,
    AUDIO_POPUP_HEIGHT, AUDIO_POPUP_WIDTH, CALENDAR_POPUP_HEIGHT, CALENDAR_POPUP_WIDTH,
    LAUNCHER_HEIGHT, LAUNCHER_WIDTH, NETWORK_POPUP_WIDTH, WORKSPACE_POPUP_HEIGHT,
    WORKSPACE_POPUP_WIDTH,
};

use super::{
    calendar::{weekday_labels, CalendarMonthModel},
    shell::{PanelRenderSignature, ThemeRenderSignature},
    time, CommitReason, CommitSurfaceKind, NiwoeShell, RepaintReason,
};

const CANVAS_RETRY_ATTEMPTS: usize = 2;

/// Unmap a layer surface by committing a null buffer.
///
/// An unmapped layer surface returns to its freshly created state, and niri
/// (smithay) takes that to include the default layer, Background. Without
/// putting the layer back, the next map draws the surface behind every
/// window, so the Hub reopened invisibly. Anchor, size and keyboard mode are
/// re-asserted by each surface's own open path.
pub(crate) fn unmap_layer_surface(
    surface: &smithay_client_toolkit::shell::wlr_layer::LayerSurface,
    layer: smithay_client_toolkit::shell::wlr_layer::Layer,
) {
    surface.wl_surface().attach(None, 0, 0);
    surface.commit();
    surface.set_layer(layer);
}

include!("render/core.rs");
include!("render/desktop_overlays.rs");
include!("render/launcher.rs");
include!("render/page.rs");
include!("render/calendar_workspace.rs");
include!("render/network_audio.rs");
include!("render/side_panel.rs");
include!("render/notifications.rs");
include!("render/popup_card.rs");
include!("render/wallpaper.rs");

/// Month name in the current language from a 1-based month number.
fn month_name(month: u8) -> &'static str {
    match month {
        1 => t!("January"),
        2 => t!("February"),
        3 => t!("March"),
        4 => t!("April"),
        5 => t!("May"),
        6 => t!("June"),
        7 => t!("July"),
        8 => t!("August"),
        9 => t!("September"),
        10 => t!("October"),
        11 => t!("November"),
        12 => t!("December"),
        _ => "",
    }
}

/// Make the four corners of a packed ARGB8888 buffer transparent so a
/// rectangular surface renders with rounded corners. Anti-aliased via a 1px
/// coverage falloff; channels are scaled together (premultiplied-safe).
/// All sizes are logical; `buf` is a canvas of the current scale.
fn round_buffer_corners(buf: &mut [u8], w: usize, h: usize, radius: i32) {
    let w = niwoe_ui::scale::len(w as u32) as usize;
    let h = niwoe_ui::scale::len(h as u32) as usize;
    let radius = niwoe_ui::scale::px(niwoe_tokens::corners::radius(radius));
    if radius <= 0 || w == 0 || h == 0 {
        return;
    }
    let rad = (radius as usize).min(w / 2).min(h / 2);
    let r = rad as f32;
    let corners = [
        (r, r, 0usize, 0usize),
        ((w - rad) as f32, r, w - rad, 0),
        (r, (h - rad) as f32, 0, h - rad),
        ((w - rad) as f32, (h - rad) as f32, w - rad, h - rad),
    ];
    for (cx, cy, x0, y0) in corners {
        for yy in 0..rad {
            for xx in 0..rad {
                let px = x0 + xx;
                let py = y0 + yy;
                let dx = (px as f32 + 0.5) - cx;
                let dy = (py as f32 + 0.5) - cy;
                let dist = (dx * dx + dy * dy).sqrt();
                let cov = (r - dist + 0.5).clamp(0.0, 1.0);
                if cov < 1.0 {
                    let idx = (py * w + px) * 4;
                    if idx + 4 <= buf.len() {
                        for k in 0..4 {
                            buf[idx + k] = (buf[idx + k] as f32 * cov).round() as u8;
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod desktop_menu_tests {
    use super::desktop_menu_panels;
    use crate::context_menu as menu;

    #[test]
    fn the_flyout_sits_beside_the_menu_and_both_fit_the_card() {
        let n = menu::desktop_item_list().len();
        for submenu_open in [false, true] {
            let panels = desktop_menu_panels(n, submenu_open);
            assert_eq!(panels.len(), if submenu_open { 2 } else { 1 });
            assert_eq!((panels[0].x, panels[0].h), (0, menu::menu_height(n)));
            for panel in &panels {
                assert!(panel.x + panel.w <= menu::total_menu_width(submenu_open));
                assert!(panel.y + panel.h <= menu::surface_height(n, submenu_open));
            }
        }
        let flyout = desktop_menu_panels(n, true)[1];
        assert_eq!(flyout.x, menu::MENU_WIDTH + menu::SUBMENU_GAP);
    }
}
