//! Where the tiled windows are. niri's window list gives a position only
//! to floating windows (`tile_pos_in_workspace_view`); a tiled window
//! has its column and place in it, and its size. Within a workspace the
//! columns lie side by side `gap` apart and fill the height of the
//! working area, so only one offset is unknown: how far the view is
//! scrolled. The focused window answers it: niri draws its focus ring in
//! the accent just outside the tile, and the frozen picture shows that
//! ring. Without the ring (another colour, no focused tiled window) the
//! view is only certain when all columns fit on the screen: then they
//! start at the left gap.

use niwoe_niri::{Window, Workspace};

use crate::geometry::Rect;

/// How far a channel of the frozen picture may be from the ring's colour.
pub const RING_TOLERANCE: u8 = 12;

/// A column's width and its tiles: (index in the column, index in the
/// window list, height).
type Column = (f64, Vec<(usize, usize, f64)>);

/// Positions for the tiled windows of `output`'s active workspace, put
/// into their `tile_pos_in_workspace_view`. `ring(x, y)` tells whether the
/// frozen picture shows the focus ring's colour at a logical point.
pub fn place(
    windows: &mut [Window],
    workspaces: &[Workspace],
    output: &str,
    bounds: Rect,
    gap: f64,
    ring: impl Fn(i32, i32) -> bool,
) {
    let Some(workspace) = workspaces
        .iter()
        .find(|w| w.is_active && w.output.as_deref() == Some(output))
    else {
        return;
    };
    // Columns: width and the tiles from the top, by niri's 1-based index.
    let mut columns: Vec<Column> = Vec::new();
    for (index, w) in windows.iter().enumerate() {
        if w.workspace_id != Some(workspace.id) || w.is_floating {
            continue;
        }
        let Some((col, tile)) = w.layout.pos_in_scrolling_layout else {
            continue;
        };
        if col == 0 || col > 64 {
            continue;
        }
        if columns.len() < col {
            columns.resize(col, (0.0, Vec::new()));
        }
        let (tw, th) = w.layout.tile_size;
        let column = &mut columns[col - 1];
        column.0 = column.0.max(tw);
        column.1.push((tile, index, th));
    }
    if columns.is_empty() {
        return;
    }
    // Relative places: x from the first column, y from the column's top.
    let mut places: Vec<(usize, f64, f64, f64, f64)> = Vec::new();
    let mut x = 0.0;
    for (width, tiles) in &mut columns {
        tiles.sort_by_key(|(tile, _, _)| *tile);
        let mut y = 0.0;
        for &(_, index, height) in tiles.iter() {
            let (tw, _) = windows[index].layout.tile_size;
            places.push((index, x, y, tw, height));
            y += height + gap;
        }
        x += *width + gap;
    }
    let total_width = x - gap;
    let column_height = |col: &Column| {
        col.1.iter().map(|t| t.2).sum::<f64>() + gap * (col.1.len().max(1) - 1) as f64
    };
    // Columns fill the working area; without a strut at the bottom they
    // end one gap above the screen's edge.
    let tallest = columns.iter().map(column_height).fold(0.0, f64::max);
    let mut origin = None;
    let focused = windows
        .iter()
        .position(|w| w.is_focused && w.workspace_id == Some(workspace.id))
        .or_else(|| {
            let id = workspace.active_window_id?;
            windows.iter().position(|w| w.id == id)
        });
    if let Some(&(_, fx, fy, fw, fh)) = focused.and_then(|i| places.iter().find(|p| p.0 == i)) {
        let expected_top = f64::from(bounds.h) - gap - tallest + fy;
        origin = find_ring(bounds, (fw, fh), expected_top, &ring).map(|(x, y)| (x - fx, y - fy));
    }
    if origin.is_none() && total_width + 2.0 * gap <= f64::from(bounds.w) {
        origin = Some((gap, f64::from(bounds.h) - gap - tallest));
    }
    let Some((ox, oy)) = origin else {
        return;
    };
    for (index, x, y, _, _) in places {
        windows[index].layout.tile_pos_in_workspace_view = Some((ox + x, oy + y));
    }
}

/// niri's gap between windows (`layout { gaps … }`), 16 by default.
pub fn gap_from_config(text: &str) -> f64 {
    niwoe_niri::kdl::parse(text)
        .ok()
        .and_then(|nodes| {
            nodes
                .iter()
                .filter(|n| n.name == "layout")
                .filter_map(|n| n.child("gaps")?.args.first()?.text()?.parse::<f64>().ok())
                .next_back()
        })
        .unwrap_or(16.0)
}

/// The focus ring's colour from NIWOE's `appearance.kdl` ("#rrggbb"):
/// the first `active-color` after `focus-ring`. Read as text, since the
/// file's window rules need more of KDL than the colour does.
pub fn ring_from_appearance(text: &str) -> Option<[u8; 3]> {
    let rest = &text[text.find("focus-ring")?..];
    let rest = &rest[rest.find("active-color")? + "active-color".len()..];
    let hex = rest.trim_start().strip_prefix("\"#")?;
    let byte = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

/// The top left corner of a `size` tile with the focus ring around it:
/// a row through its middle shows the ring just left and just right of
/// it, a column through its middle just above and below.
fn find_ring(
    bounds: Rect,
    (w, h): (f64, f64),
    top_guess: f64,
    ring: &impl Fn(i32, i32) -> bool,
) -> Option<(f64, f64)> {
    let (w, h) = (w.round() as i32, h.round() as i32);
    let mid_y = (top_guess + f64::from(h) / 2.0).round() as i32;
    let left = (bounds.x - w..bounds.x + bounds.w)
        .find(|&x| ring(x - 1, mid_y) && ring(x + w, mid_y) && !ring(x + w / 2, mid_y))?;
    let mid_x = (left + w / 2).clamp(bounds.x, bounds.x + bounds.w - 1);
    let guess = top_guess.round() as i32;
    let top = (guess - 64..=guess + 64)
        .find(|&y| ring(mid_x, y - 1) && ring(mid_x, y + h))
        .unwrap_or(guess);
    Some((f64::from(left), f64::from(top)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use niwoe_niri::WindowLayout;

    fn tiled(id: u64, col: usize, tile: usize, size: (f64, f64), focused: bool) -> Window {
        Window {
            id,
            title: None,
            app_id: None,
            pid: None,
            workspace_id: Some(1),
            is_focused: focused,
            is_floating: false,
            is_urgent: false,
            layout: WindowLayout {
                pos_in_scrolling_layout: Some((col, tile)),
                tile_size: size,
                window_size: (size.0 as i32, size.1 as i32),
                tile_pos_in_workspace_view: None,
                window_offset_in_tile: (0.0, 0.0),
            },
            focus_timestamp: None,
        }
    }

    fn workspace() -> Workspace {
        Workspace {
            id: 1,
            idx: 1,
            name: None,
            output: Some("V-1".into()),
            is_urgent: false,
            is_active: true,
            is_focused: true,
            active_window_id: None,
        }
    }

    const SCREEN: Rect = Rect {
        x: 0,
        y: 0,
        w: 1920,
        h: 1080,
    };

    /// A ring two pixels wide around `tile`.
    fn ring_around(tile: Rect) -> impl Fn(i32, i32) -> bool {
        move |x, y| {
            let outer = (x >= tile.x - 2 && x < tile.x + tile.w + 2)
                && (y >= tile.y - 2 && y < tile.y + tile.h + 2);
            let inner = x >= tile.x && x < tile.x + tile.w && y >= tile.y && y < tile.y + tile.h;
            outer && !inner
        }
    }

    #[test]
    fn the_focus_ring_tells_how_far_the_view_is_scrolled() {
        // Three half-wide columns, the view scrolled to the second and third;
        // the third has two tiles.
        let mut windows = [
            tiled(1, 1, 1, (936.0, 994.0), false),
            tiled(2, 2, 1, (936.0, 994.0), false),
            tiled(3, 3, 1, (936.0, 489.0), true),
            tiled(4, 3, 2, (936.0, 489.0), false),
        ];
        let third = Rect::new(968, 70, 936, 489);
        place(
            &mut windows,
            &[workspace()],
            "V-1",
            SCREEN,
            16.0,
            ring_around(third),
        );
        let pos = |i: usize| windows[i].layout.tile_pos_in_workspace_view;
        assert_eq!(pos(2), Some((968.0, 70.0)));
        assert_eq!(pos(3), Some((968.0, 70.0 + 489.0 + 16.0)));
        assert_eq!(pos(1), Some((16.0, 70.0)));
        assert_eq!(pos(0), Some((16.0 - 952.0, 70.0)));
    }

    #[test]
    fn gap_and_ring_colour_come_from_niris_configuration() {
        assert_eq!(gap_from_config("layout {\n    gaps 24\n}\n"), 24.0);
        assert_eq!(gap_from_config("binds { }\n"), 16.0);
        let shipped = include_str!("../../../system/niri/config.kdl");
        assert!(
            niwoe_niri::kdl::parse(shipped).is_ok(),
            "the shipped file parses"
        );
        assert_eq!(
            gap_from_config(&shipped.replace("gaps 16", "gaps 12")),
            12.0
        );
        let appearance = "layout {\n    focus-ring {\n        active-color \"#6ea8ff\"\n    }\n}\n";
        assert_eq!(ring_from_appearance(appearance), Some([0x6e, 0xa8, 0xff]));
        assert_eq!(ring_from_appearance("layout { }"), None);
        let with_rules = format!("{appearance}window-rule {{\n    match is-active=false\n}}\n");
        assert_eq!(ring_from_appearance(&with_rules), Some([0x6e, 0xa8, 0xff]));
    }

    #[test]
    fn without_a_ring_only_columns_that_fit_are_placed() {
        let mut fits = [tiled(1, 1, 1, (936.0, 994.0), true)];
        place(&mut fits, &[workspace()], "V-1", SCREEN, 16.0, |_, _| false);
        assert_eq!(
            fits[0].layout.tile_pos_in_workspace_view,
            Some((16.0, 70.0))
        );

        let mut wide = [
            tiled(1, 1, 1, (936.0, 994.0), true),
            tiled(2, 2, 1, (936.0, 994.0), false),
            tiled(3, 3, 1, (936.0, 994.0), false),
        ];
        place(&mut wide, &[workspace()], "V-1", SCREEN, 16.0, |_, _| false);
        assert!(wide
            .iter()
            .all(|w| w.layout.tile_pos_in_workspace_view.is_none()));
    }
}
