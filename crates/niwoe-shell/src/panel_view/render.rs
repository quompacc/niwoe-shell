fn collect_click_zones(
    widget: &dyn Widget,
    node: &LayoutNode,
    parent_x: i32,
    parent_y: i32,
    out: &mut Vec<ClickZone>,
) {
    let abs_x = parent_x + node.rect.x;
    let abs_y = parent_y + node.rect.y;

    let action = widget
        .id()
        .and_then(action_for_id_as_click)
        .or_else(|| widget.pinned_app_idx().map(ClickAction::LaunchPinnedApp))
        .or_else(|| {
            widget
                .focus_window_id()
                .map(|id| ClickAction::FocusWindow(id.to_string()))
        });

    if let Some(action) = action {
        out.push(ClickZone {
            id: widget.id().map(str::to_string),
            rect: ShellRect {
                x: abs_x,
                y: abs_y,
                w: node.rect.width,
                h: node.rect.height,
            },
            action,
        });
    }

    for (child, child_node) in widget.children().iter().zip(node.children.iter()) {
        collect_click_zones(child.as_ref(), child_node, abs_x, abs_y, out);
    }
}

// ── draw_panel_ui ───────────────────────────────────────────────────────────

fn blit_rgba_to_argb(src: &[u8], dst: &mut [u8]) {
    if src.len() != dst.len() || !src.len().is_multiple_of(4) {
        return;
    }
    for (rgba, argb) in src
        .as_chunks::<4>()
        .0
        .iter()
        .zip(dst.as_chunks_mut::<4>().0.iter_mut())
    {
        argb[0] = rgba[2];
        argb[1] = rgba[1];
        argb[2] = rgba[0];
        argb[3] = rgba[3];
    }
}

/// The rectangles of the three islands, surface-local: left, middle, right.
pub(crate) type PanelIslands = [ShellRect; 3];
const NO_ISLANDS: PanelIslands = [ShellRect {
    x: 0,
    y: 0,
    w: 0,
    h: 0,
}; 3];

/// Where the islands of a laid-out panel tree are.
fn island_rects(layout: &LayoutNode) -> PanelIslands {
    let mut out = NO_ISLANDS;
    for (slot, track) in out.iter_mut().zip(layout.children.iter()) {
        if let Some(island) = track.children.first() {
            *slot = ShellRect {
                x: layout.rect.x + track.rect.x + island.rect.x,
                y: layout.rect.y + track.rect.y + island.rect.y,
                w: island.rect.width,
                h: island.rect.height,
            };
        }
    }
    out
}

/// Draw the panel into `canvas` (ARGB) and return where its islands are.
pub(crate) fn draw_panel_ui(
    canvas: &mut [u8],
    height: u32,
    input: PanelInputs<'_>,
    theme_config: &niwoe_config::ThemeConfig,
    state_fn: &dyn Fn(&[usize]) -> WidgetState,
    clicks_out: &mut Vec<ClickZone>,
) -> PanelIslands {
    let width = input.width;
    let expected_len = (width as usize)
        .saturating_mul(height as usize)
        .saturating_mul(4);
    let none = NO_ISLANDS;
    if canvas.len() != expected_len {
        tracing::warn!(
            "draw_panel_ui: canvas size mismatch, expected {} got {}",
            expected_len,
            canvas.len()
        );
        return none;
    }

    let theme = glass_theme_from_config(theme_config);
    let root = build_panel_widget_tree(input, &theme);
    let Ok(layout) = compute_layout(&*root, PixelSize { width, height }) else {
        return none;
    };
    let Some(mut pixmap) = crate::render_scratch::pixmap(width, height) else {
        return none;
    };
    let islands = island_rects(&layout.root);
    {
        let mut pc = pixmap.as_mut();
        // Each island is glass: the tint over the compositor's blur, a
        // quiet border and a light edge along its top.
        let tint = theme_config.glass_tint_color();
        let fill = Color::rgba(
            tint.r,
            tint.g,
            tint.b,
            theme_config
                .decorations
                .shell_surface_fill_alpha(ThemeSurface::Panel),
        );
        let border = crate::ui::tokens::glass_border_from_config(theme_config);
        let highlight = PanelTokens::DEFAULT.island_highlight_alpha;
        for island in islands.iter().filter(|island| island.w > 0) {
            let area = Rect {
                x: island.x,
                y: island.y,
                width: island.w,
                height: island.h,
            };
            let radius = PanelTokens::DEFAULT.edge_radius;
            if let Some(path) = rounded_rect_path(area, radius) {
                paint_fill(&mut pc, &path, fill);
            }
            let inner = Rect {
                x: area.x + 1,
                y: area.y + 1,
                width: area.width - 2,
                height: area.height - 2,
            };
            if let Some(path) = rounded_rect_path(inner, radius - 1) {
                niwoe_ui::effect::paint_border(&mut pc, &path, border, 1.0);
            }
            let edge = Rect {
                x: area.x + radius,
                y: area.y + 1,
                width: area.width - 2 * radius,
                height: 1,
            };
            if let Some(path) = rounded_rect_path(edge, 0) {
                paint_fill(&mut pc, &path, Color {
                    a: highlight,
                    ..Interaction::DEFAULT.neutral_hover
                });
            }
        }
        let _ = render(&*root, &layout, &mut pc, &theme, state_fn);
    }
    blit_rgba_to_argb(pixmap.data(), canvas);

    clicks_out.clear();
    collect_click_zones(&*root, &layout.root, 0, 0, clicks_out);
    islands
}
