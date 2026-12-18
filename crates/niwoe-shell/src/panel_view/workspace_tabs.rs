const TAB_IDS: [&str; niwoe_config::MAX_WORKSPACES] = [
    "panel-workspace-1",
    "panel-workspace-2",
    "panel-workspace-3",
    "panel-workspace-4",
    "panel-workspace-5",
    "panel-workspace-6",
    "panel-workspace-7",
    "panel-workspace-8",
    "panel-workspace-9",
    "panel-workspace-10",
    "panel-workspace-11",
    "panel-workspace-12",
    "panel-workspace-13",
    "panel-workspace-14",
    "panel-workspace-15",
    "panel-workspace-16",
    "panel-workspace-17",
    "panel-workspace-18",
    "panel-workspace-19",
    "panel-workspace-20",
    "panel-workspace-21",
    "panel-workspace-22",
    "panel-workspace-23",
    "panel-workspace-24",
    "panel-workspace-25",
    "panel-workspace-26",
    "panel-workspace-27",
    "panel-workspace-28",
    "panel-workspace-29",
    "panel-workspace-30",
    "panel-workspace-31",
    "panel-workspace-32",
    "panel-workspace-33",
    "panel-workspace-34",
    "panel-workspace-35",
    "panel-workspace-36",
    "panel-workspace-37",
    "panel-workspace-38",
    "panel-workspace-39",
    "panel-workspace-40",
    "panel-workspace-41",
    "panel-workspace-42",
    "panel-workspace-43",
    "panel-workspace-44",
    "panel-workspace-45",
    "panel-workspace-46",
    "panel-workspace-47",
    "panel-workspace-48",
    "panel-workspace-49",
    "panel-workspace-50",
    "panel-workspace-51",
    "panel-workspace-52",
    "panel-workspace-53",
    "panel-workspace-54",
    "panel-workspace-55",
    "panel-workspace-56",
    "panel-workspace-57",
    "panel-workspace-58",
    "panel-workspace-59",
    "panel-workspace-60",
    "panel-workspace-61",
    "panel-workspace-62",
    "panel-workspace-63",
    "panel-workspace-64",
];

/// Fixed pages in niri order keep the active workspace visible without MRU sorting.
/// Workspaces beyond the available width stay reachable through the overflow control.
fn visible_workspaces(total: u8, capacity: usize, active: u8) -> std::ops::RangeInclusive<u8> {
    let total = total.clamp(1, TAB_IDS.len() as u8);
    let count = capacity.clamp(1, total as usize) as u8;
    let start = active.clamp(1, total).saturating_sub(1) / count * count + 1;
    start..=start.saturating_add(count - 1).min(total)
}

struct WorkspaceTab {
    occupied: bool,
    workspace: u8,
    label: String,
    active: bool,
}

impl Widget for WorkspaceTab {
    fn id(&self) -> Option<&'static str> {
        TAB_IDS
            .get(self.workspace.saturating_sub(1) as usize)
            .copied()
    }

    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            size: UiSize {
                width: ui_length(PanelTokens::DEFAULT.workspace_tab_width as f32),
                height: ui_length(CHIP_H as f32),
            },
            flex_shrink: 0.0,
            ..Default::default()
        }
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        paint_panel_control_background(area, canvas, theme, state);
        let color = if self.active {
            theme.palette.accent
        } else {
            theme.palette.text
        };
        let mut label = self.label.clone();
        let limit = area.width
            - 2 * theme.spacing.sm
            - Typography::DEFAULT.caption_size as i32
            - theme.spacing.sm;
        if measure_text(&label, FONT_SIZE).0 > limit {
            while !label.is_empty() && measure_text(&format!("{label}…"), FONT_SIZE).0 > limit {
                label.pop();
            }
            label.push('…');
        }
        let (width, text_height) = measure_text(&label, FONT_SIZE);
        let symbol_size = Typography::DEFAULT.caption_size as i32;
        let content_width = symbol_size + theme.spacing.sm + width;
        let content_x = area.x + (area.width - content_width) / 2;
        let symbol = Rect {
            x: content_x,
            y: area.y + (area.height - symbol_size) / 2,
            width: symbol_size,
            height: symbol_size,
        };
        if self.active {
            if let Some(path) = rounded_rect_path(area, niwoe_tokens::Radius::DEFAULT.sm) {
                paint_fill(
                    canvas,
                    &path,
                    Color::rgba(color.r, color.g, color.b, PanelTokens::DEFAULT.active_alpha),
                );
            }
        }
        if let Some(path) = rounded_rect_path(symbol, niwoe_tokens::Radius::DEFAULT.sm) {
            niwoe_ui::effect::paint_border(
                canvas,
                &path,
                color,
                niwoe_tokens::Controls::BORDER as f32,
            );
        }
        if self.occupied {
            let size = niwoe_tokens::WorkspaceSwitcher::DEFAULT.occupied_dot_size;
            let dot = Rect { x: symbol.x + (symbol.width - size) / 2,
                y: symbol.y + (symbol.height - size) / 2, width: size, height: size };
            if let Some(path) = rounded_rect_path(dot, niwoe_tokens::Radius::DEFAULT.sm) {
                paint_fill(canvas, &path, theme.palette.text_dim);
            }
        }
        paint_text(
            canvas,
            &label,
            content_x + symbol_size + theme.spacing.sm,
            // Number labels have no descenders. Center their actual
            // measured ink height rather than subtracting a spacing token.
            area.y + (area.height + text_height) / 2,
            FONT_SIZE,
            theme.palette.text,
        );
        if self.active {
            if let Some(path) = rounded_rect_path(area, niwoe_tokens::Radius::DEFAULT.sm) {
                // Match the mockup's outlined active tab, without adding another titlebar.
                niwoe_ui::effect::paint_border(
                    canvas,
                    &path,
                    color,
                    niwoe_tokens::Controls::BORDER as f32,
                );
            }
        }
    }
}

#[cfg(test)]
mod workspace_tab_tests {
    use super::*;
    #[test]
    fn tab_label_ink_is_vertically_centered() {
        let theme = Theme::TOKYO_NIGHT_METRO;
        let area = Rect {
            x: 0,
            y: 0,
            width: PanelTokens::DEFAULT.workspace_tab_width as i32,
            height: CHIP_H,
        };
        for workspace in 1..=9 {
            let mut image = Pixmap::new(area.width as u32, area.height as u32).unwrap();
            WorkspaceTab {
                occupied: false,
                workspace,
                label: format!("{workspace}"),
                active: false,
            }
            .paint(area, &mut image.as_mut(), &theme, WidgetState::Idle);
            let rows: Vec<_> = image
                .data()
                .as_chunks::<4>()
                .0
                .iter()
                .enumerate()
                // Include antialiased ink, excluding the symbol on the left.
                .filter(|(index, pixel)| {
                    pixel[3] > 0 && *index as i32 % area.width > area.width / 2
                })
                .map(|(index, _)| index as i32 / area.width)
                .collect();
            let top = *rows.iter().min().expect("visible text ink");
            let bottom = *rows.iter().max().unwrap();
            assert!(
                (top + bottom + 1 - area.height).abs() <= 2,
                "tab {workspace}: ink {top}..{bottom} is not centered"
            );
        }
    }

    #[test]
    fn visible_tab_sequence_is_stable_and_bounded() {
        for capacity in [0, 1, 3, 9, 20] {
            let tabs = visible_workspaces(9, capacity, 1);
            assert_eq!(*tabs.start(), 1);
            assert!(*tabs.end() <= 9);
            assert_eq!(tabs.count(), capacity.clamp(1, 9));
        }
    }

    #[test]
    fn every_active_workspace_is_visible_on_a_bounded_ordered_page() {
        for total in [1, 9, 64] {
            for capacity in [1, 4, 9] {
                for active in 1..=total {
                    let page = visible_workspaces(total, capacity, active);
                    assert!(page.contains(&active));
                    assert!(page.clone().count() <= capacity);
                    for peer in page.clone() { assert_eq!(visible_workspaces(total, capacity, peer), page); }
                }
            }
        }
    }
}
