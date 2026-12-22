fn build_display_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    use niwoe_ui::effect::Symbol;
    let c = SETTINGS_CHROME;
    let row_w = settings_group_inner_width(ctx.content_w);
    let mut rows: Vec<Box<dyn Widget>> = Vec::new();
    let outputs = ctx.output_workspaces.len().min(DISPLAY_OUTPUT_MAX);
    if outputs == 0 {
        rows.push(settings_text_row(
            t!("No displays available"),
            t!("The display information has not arrived yet."),
            row_w,
            None,
            false,
            Some(Symbol::Monitor),
            None,
            ctx.pal,
        ));
    } else {
        let idx = ctx.display_pages.output.min(outputs - 1);
        let output = &ctx.output_workspaces[idx];
        let expanded = ctx.display_mode_dropdown_open == Some(idx);
        // The list of modes needs the room of the picture.
        let map = !expanded && placed_outputs(ctx.output_workspaces).len() > 1;
        if map {
            rows.push(build_display_map(ctx, idx));
            if ctx.display_trial_seconds.is_none() {
                rows.push(display_sides(ctx, idx));
            }
        } else if outputs > 1 {
            rows.push(display_navigation(
                row_w, idx, outputs, false, outputs, outputs,
            ));
        }
        if let Some(seconds) = ctx.display_trial_seconds {
            rows.push(settings_text_row(
                t!("Keep the change?"),
                t!("Without confirmation it is undone in {seconds} s.", seconds = seconds),
                row_w,
                None,
                true,
                Some(Symbol::Monitor),
                None,
                ctx.pal,
            ));
            let button = |id: &'static str, label: &'static str| {
                Box::new(SettingsControl {
                    id: Some(id),
                    kind: niwoe_ui::widget::ComponentKind::Button,
                    disabled: false,
                    label: label.into(),
                    selected: false,
                    width: c.cursor_size_width,
                }) as Box<dyn Widget>
            };
            rows.push(Box::new(Container::row(
                c.option_gap,
                vec![
                    button("display-keep", t!("Keep")),
                    button("display-revert", t!("Undo")),
                ],
            )));
        }
        let title = t!(
            "Display {number}{note}",
            number = idx + 1,
            note = if output.primary {
                t!(" · Primary display")
            } else {
                ""
            }
        );
        let subtitle = selected_display_mode(output)
            .map(display_mode_label)
            .unwrap_or_else(|| t!("Current mode unavailable").into());
        if !map {
            rows.push(settings_text_row(
                title,
                subtitle,
                row_w,
                None,
                false,
                Some(Symbol::Monitor),
                None,
                ctx.pal,
            ));
        }
        let indices = display_mode_indices(output);
        let combo_label = selected_display_mode(output)
            .map(display_mode_label)
            .unwrap_or_else(|| t!("No modes available").into());
        rows.push(settings_text_row(
            t!("Resolution and refresh rate"),
            combo_label,
            row_w,
            (!indices.is_empty()).then(|| DISPLAY_MODE_TOGGLE_IDS[idx]),
            false,
            None,
            Some(if expanded {
                Symbol::ChevronUp
            } else {
                Symbol::ChevronDown
            }),
            ctx.pal,
        ));
        let scale = t!("{percent}%", percent = niwoe_i18n::decimal(output.scale_millis as f64 / 10.0, 1));
        let rotation = match output.transform.as_deref() {
            Some("90" | "_90") => "90°",
            Some("180" | "_180") => "180°",
            Some("270" | "_270") => "270°",
            Some("Flipped") => t!("Flipped"),
            Some("Flipped90") => t!("Flipped · 90°"),
            Some("Flipped180") => t!("Flipped · 180°"),
            Some("Flipped270") => t!("Flipped · 270°"),
            Some("Normal" | "") => "0°",
            _ => t!("Orientation unknown"),
        };
        // The primary output only matters with more than one.
        let columns = if outputs > 1 { 3 } else { 2 };
        let width = (row_w - c.display_control_gap * (columns - 1)) / columns;
        let mut controls = vec![
                settings_text_row(
                    t!("Primary display"),
                    if output.primary {
                        t!("Selected")
                    } else {
                        t!("Make primary")
                    },
                    width,
                    (!output.primary).then(|| DISPLAY_PRIMARY_IDS[idx]),
                    output.primary,
                    None,
                    output.primary.then_some(Symbol::Check),
                    ctx.pal,
                ),
                settings_text_row(
                    t!("Scale"),
                    scale,
                    width,
                    Some(DISPLAY_SCALE_IDS[idx]),
                    false,
                    None,
                    None,
                    ctx.pal,
                ),
                settings_text_row(
                    t!("Rotation"),
                    rotation,
                    width,
                    Some(DISPLAY_ROTATE_IDS[idx]),
                    false,
                    None,
                    None,
                    ctx.pal,
                ),
        ];
        if outputs < 2 {
            controls.remove(0);
        }
        rows.push(Box::new(Container::row(c.display_control_gap, controls)));
        if expanded {
            let slots = display_mode_page_size(ctx.content_h);
            let pages = indices.len().div_ceil(slots).max(1);
            let page = ctx.display_pages.modes.min(pages - 1);
            for mode_idx in indices.iter().skip(page * slots).take(slots) {
                let mode = &output.modes[*mode_idx];
                let subtitle = match (mode.current, mode.preferred) {
                    (true, true) => t!("Current · Preferred mode"),
                    (true, false) => t!("Current"),
                    (false, true) => t!("Preferred mode"),
                    (false, false) => t!("Available mode"),
                };
                rows.push(settings_text_row(
                    display_mode_label(mode),
                    subtitle,
                    row_w,
                    display_mode_option_id(idx, *mode_idx),
                    mode.current,
                    None,
                    mode.current.then_some(Symbol::Check),
                    ctx.pal,
                ));
            }
            let total = output
                .modes
                .iter()
                .filter(|mode| mode.width > 0 && mode.height > 0)
                .count();
            rows.push(display_navigation(
                row_w,
                page,
                pages,
                true,
                indices.len(),
                total,
            ));
        }
    }
    build_settings_group_page(
        ctx.content_w,
        ctx.content_h,
        t!("Connected displays"),
        if outputs > 1 {
            t!("Drag the displays to match how they stand on your desk. Click one to select it.")
        } else {
            t!("Adjust resolution, scale or orientation.")
        },
        Box::new(Container::column(c.option_gap, rows)),
    )
}
