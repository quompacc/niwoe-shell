//! The windows a screen shows, from niri's window list: those on the
//! screen's active workspace that have a place in its view, topmost first.
//!
//! `tile_pos_in_workspace_view` is in logical pixels from the screen's top
//! left corner (seen in the VM with niri 26.04). niri sets it only for
//! floating windows; `tiled` fills it in for the tiled ones. Floating
//! windows lie above tiled ones; among them the one focused last is on
//! top. A window without a position is not offered.

use niwoe_niri::{Window, Workspace};

use crate::geometry::Rect;
use crate::session::Candidate;

/// The windows on `output`'s active workspace inside `bounds` (the screen
/// at the origin), topmost first, and the focused window's id.
pub fn on_screen(
    windows: &[Window],
    workspaces: &[Workspace],
    output: &str,
    bounds: Rect,
) -> (Vec<Candidate>, Option<u64>) {
    let Some(active) = workspaces
        .iter()
        .find(|w| w.is_active && w.output.as_deref() == Some(output))
        .map(|w| w.id)
    else {
        return (Vec::new(), None);
    };
    let mut shown: Vec<(&Window, Rect)> = windows
        .iter()
        .filter(|w| w.workspace_id == Some(active))
        .filter_map(|w| {
            let (tx, ty) = w.layout.tile_pos_in_workspace_view?;
            let (ox, oy) = w.layout.window_offset_in_tile;
            let (ww, wh) = w.layout.window_size;
            let rect = Rect::new((tx + ox).round() as i32, (ty + oy).round() as i32, ww, wh);
            let visible = rect.intersect(bounds);
            (!visible.is_empty()).then_some((w, visible))
        })
        .collect();
    let stamp = |w: &Window| w.focus_timestamp.map(|t| (t.secs, t.nanos));
    shown.sort_by(|(a, _), (b, _)| {
        b.is_floating
            .cmp(&a.is_floating)
            .then(b.is_focused.cmp(&a.is_focused))
            .then(stamp(b).cmp(&stamp(a)))
    });
    let focused = shown.iter().find(|(w, _)| w.is_focused).map(|(w, _)| w.id);
    let list = shown
        .into_iter()
        .map(|(w, rect)| Candidate {
            id: w.id,
            rect,
            title: w.title.clone().unwrap_or_default(),
            app_id: w.app_id.clone().unwrap_or_default(),
        })
        .collect();
    (list, focused)
}

#[cfg(test)]
mod tests {
    use super::*;
    use niwoe_niri::WindowLayout;

    fn window(id: u64, ws: u64, pos: Option<(f64, f64)>, floating: bool, focused: bool) -> Window {
        Window {
            id,
            title: Some(format!("Fenster {id}")),
            app_id: Some("kitty".into()),
            pid: None,
            workspace_id: Some(ws),
            is_focused: focused,
            is_floating: floating,
            is_urgent: false,
            layout: WindowLayout {
                pos_in_scrolling_layout: None,
                tile_size: (500.0, 400.0),
                window_size: (496, 396),
                tile_pos_in_workspace_view: pos,
                window_offset_in_tile: (2.0, 2.0),
            },
            focus_timestamp: None,
        }
    }

    fn workspace(id: u64, output: &str, active: bool) -> Workspace {
        Workspace {
            id,
            idx: 1,
            name: None,
            output: Some(output.into()),
            is_urgent: false,
            is_active: active,
            is_focused: false,
            active_window_id: None,
        }
    }

    #[test]
    fn only_placed_windows_of_the_active_workspace_floating_first() {
        let windows = [
            window(1, 10, Some((16.0, 70.0)), false, true),
            window(2, 10, Some((300.0, 200.0)), true, false),
            window(3, 10, None, false, false),
            window(4, 11, Some((16.0, 70.0)), false, false),
            window(5, 10, Some((5000.0, 70.0)), false, false),
            window(6, 12, Some((16.0, 70.0)), false, false),
        ];
        let workspaces = [
            workspace(10, "DP-1", true),
            workspace(11, "DP-1", false),
            workspace(12, "HDMI-A-1", true),
        ];
        let (list, focused) = on_screen(&windows, &workspaces, "DP-1", Rect::new(0, 0, 1920, 1080));
        let ids: Vec<u64> = list.iter().map(|c| c.id).collect();
        assert_eq!(ids, [2, 1]);
        assert_eq!(focused, Some(1));
        assert_eq!(list[1].rect, Rect::new(18, 72, 496, 396));
    }

    #[test]
    fn windows_reaching_past_the_edge_are_cut() {
        let windows = [window(1, 10, Some((1700.0, 0.0)), false, false)];
        let (list, _) = on_screen(
            &windows,
            &[workspace(10, "DP-1", true)],
            "DP-1",
            Rect::new(0, 0, 1920, 1080),
        );
        assert_eq!(list[0].rect, Rect::new(1702, 2, 218, 396));
        assert!(on_screen(&windows, &[], "DP-1", Rect::new(0, 0, 10, 10))
            .0
            .is_empty());
    }
}
