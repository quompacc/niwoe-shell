/// The monitors as they stand, to be dragged, and below them the settings of
/// the chosen one.
fn build_display_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    let outputs = ctx.output_workspaces.len().min(DISPLAY_OUTPUT_MAX);
    if outputs == 0 {
        let none = FormRow::new(
            t!("No displays available"),
            t!("The display information has not arrived yet."),
            None,
        );
        return build_form_page(ctx, vec![form_card(ctx, "", [none])]);
    }
    let chosen = ctx.display_pages.output.min(outputs - 1);
    let mut cards = Vec::new();
    if let Some(seconds) = ctx.display_trial_seconds {
        cards.push(form_card(ctx, "", [display_trial_row(seconds)]));
    }
    if placed_outputs(ctx.output_workspaces).len() > 1 {
        let card = form_card(ctx, "", [display_side_row(ctx, chosen)]);
        let (map, height) = build_display_map(ctx, chosen);
        cards.push(card.below(map, height));
    } else if outputs > 1 {
        let names: Vec<_> = (1..=outputs)
            .map(|number| t!("Display {number}", number = number))
            .collect();
        let choices = names
            .iter()
            .enumerate()
            .map(|(i, name)| (DISPLAY_SELECT_IDS[i], name.as_str(), i == chosen));
        let rows = list_rows(ctx, LIST_DISPLAY, (t!("Display"), ""), "", choices);
        cards.push(form_card(ctx, "", rows));
    }
    cards.push(display_settings_card(ctx, chosen, outputs));
    build_form_page(ctx, cards)
}

/// A change waits for "Keep".
fn display_trial_row(seconds: u64) -> FormRow {
    let gap = SETTINGS_CHROME.option_gap;
    let form = niwoe_tokens::Form::DEFAULT;
    let button = |id, label: &'static str, primary| {
        Box::new(FormButton {
            id: Some(id),
            label: label.into(),
            primary,
        }) as Box<dyn Widget>
    };
    let buttons = Container::new(
        WidgetStyle {
            size: UiSize {
                width: ui_length((form.control_width * 2 + gap) as f32),
                height: ui_length(form.segments_height as f32),
            },
            gap: UiSize {
                width: ui_length(gap as f32),
                height: ui_length(0.0_f32),
            },
            ..Default::default()
        },
        vec![
            button("display-revert", t!("Undo"), false),
            button("display-keep", t!("Keep"), true),
        ],
    );
    FormRow::new(
        t!("Keep the change?"),
        t!("Otherwise undone in {seconds} s.", seconds = seconds),
        Some(Box::new(buttons)),
    )
}

/// Where the chosen monitor stands, for those who do not drag it.
fn display_side_row(ctx: &SettingsContentContext<'_>, chosen: usize) -> FormRow {
    use crate::output_layout::{side_of, Side};
    let placed = placed_outputs(ctx.output_workspaces);
    let places: Vec<_> = placed.iter().map(|(_, place)| *place).collect();
    let side = placed
        .iter()
        .position(|(index, _)| *index == chosen)
        .and_then(|own| side_of(&places, own));
    let sides = [
        ("display-side-left", t!("Left"), Side::Left),
        ("display-side-right", t!("Right"), Side::Right),
        ("display-side-above", t!("Above"), Side::Above),
        ("display-side-below", t!("Below"), Side::Below),
    ]
    .map(|(id, label, own)| (id, label, side == Some(own)));
    segment_row(
        t!("Position of display {number}", number = chosen + 1),
        t!("Or drag it in the picture."),
        sides,
    )
}

fn display_settings_card(
    ctx: &SettingsContentContext<'_>,
    chosen: usize,
    outputs: usize,
) -> FormCard {
    let output = &ctx.output_workspaces[chosen];
    let current = selected_display_mode(output);
    let modes: Vec<_> = display_mode_indices(output)
        .into_iter()
        .filter_map(|index| {
            let mode = &output.modes[index];
            let label = display_mode_label(mode);
            let selected = current.is_some_and(|current| std::ptr::eq(current, mode));
            display_mode_option_id(chosen, index).map(|id| (id, label, selected))
        })
        .collect();
    let mut rows = if modes.is_empty() {
        vec![FormRow::new(
            t!("Resolution"),
            t!("No modes available"),
            None,
        )]
    } else {
        list_rows(
            ctx,
            LIST_DISPLAY_MODE,
            (t!("Resolution"), t!("With the refresh rate.")),
            "",
            modes.iter().map(|(id, label, on)| (*id, label.as_str(), *on)),
        )
    };
    let percent = |millis: u32| {
        let places = usize::from(!millis.is_multiple_of(10));
        let number = niwoe_i18n::decimal(f64::from(millis) / 10.0, places);
        t!("{percent}%", percent = number)
    };
    let scales = DISPLAY_SCALES.map(|(id, millis)| (id, percent(millis), millis));
    rows.extend(list_rows(
        ctx,
        LIST_DISPLAY_SCALE,
        (t!("Scale"), t!("How large everything is on this display.")),
        &percent(output.scale_millis),
        scales
            .iter()
            .map(|(id, label, millis)| (*id, label.as_str(), *millis == output.scale_millis)),
    ));
    let turned = match output.transform.as_deref() {
        None | Some("") => "Normal",
        Some(transform) => transform.trim_start_matches('_'),
    };
    let mirrored = if turned.starts_with("Flipped") {
        t!("Flipped")
    } else {
        ""
    };
    rows.push(segment_row(
        t!("Rotation"),
        mirrored,
        DISPLAY_TURNS.map(|(id, turn, label)| (id, label, turn == turned)),
    ));
    // It only matters with more than one.
    if outputs > 1 {
        let control: Box<dyn Widget> = if output.primary {
            Box::new(FormValue(t!("This display").into()))
        } else {
            Box::new(FormButton {
                id: Some(DISPLAY_PRIMARY_IDS[chosen]),
                label: t!("Make primary").into(),
                primary: false,
            })
        };
        rows.push(FormRow::new(
            t!("Primary display"),
            t!("Work starts here after logging in."),
            Some(control),
        ));
    }
    let heading = t!("Display {number}", number = chosen + 1);
    let heading = match output.output_name.as_deref() {
        Some(name) => format!("{heading} · {name}"),
        None => heading,
    };
    form_card(ctx, heading, rows)
}
