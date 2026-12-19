fn build_input_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    use crate::input_settings as input;
    let c = SETTINGS_CHROME;
    let row_w = settings_group_inner_width(ctx.content_w);
    let chip = |id: &'static str, label: &'static str, selected: bool, width: i32| {
        Box::new(SettingsControl {
            id: Some(id),
            kind: niwoe_ui::widget::ComponentKind::Chip,
            disabled: false,
            label: label.into(),
            selected,
            width,
        }) as Box<dyn Widget>
    };
    let mut rows: Vec<Box<dyn Widget>> = Vec::new();
    let section = |rows: &mut Vec<Box<dyn Widget>>, text, chips: Vec<Box<dyn Widget>>| {
        rows.push(Box::new(SidebarSectionLabel {
            text,
            width: row_w,
            pad_top: if rows.is_empty() { 0 } else { c.group_gap },
        }));
        rows.push(Box::new(Container::row(c.option_gap, chips)));
    };
    let cfg = ctx.input;
    section(
        &mut rows,
        "TASTATURLAYOUT",
        input::LAYOUTS
            .iter()
            .map(|(id, code, label)| {
                let selected = cfg.keyboard_layout.as_deref() == Some(*code);
                chip(id, label, selected, c.cursor_size_width)
            })
            .collect(),
    );
    let delay = cfg.repeat_delay.unwrap_or(input::DEFAULT_REPEAT_DELAY);
    section(
        &mut rows,
        "TASTENWIEDERHOLUNG · VERZÖGERUNG",
        input::REPEAT_DELAYS
            .iter()
            .map(|(id, ms, label)| chip(id, label, *ms == delay, c.cursor_size_width))
            .collect(),
    );
    let rate = cfg.repeat_rate.unwrap_or(input::DEFAULT_REPEAT_RATE);
    section(
        &mut rows,
        "TASTENWIEDERHOLUNG · GESCHWINDIGKEIT",
        input::REPEAT_RATES
            .iter()
            .map(|(id, r, label)| chip(id, label, *r == rate, c.cursor_size_width))
            .collect(),
    );
    section(
        &mut rows,
        "MAUS · ZEIGERGESCHWINDIGKEIT",
        input::MOUSE_SPEEDS
            .iter()
            .map(|(id, speed, label)| {
                let selected = input::same_speed(cfg.mouse_speed, *speed);
                chip(id, label, selected, c.cursor_size_width)
            })
            .collect(),
    );
    // Only machines with a touchpad get its settings.
    if ctx.touchpad_present {
        section(
            &mut rows,
            "TOUCHPAD · ZEIGERGESCHWINDIGKEIT",
            input::TOUCHPAD_SPEEDS
                .iter()
                .map(|(id, speed, label)| {
                    let selected = input::same_speed(cfg.touchpad_speed, *speed);
                    chip(id, label, selected, c.cursor_size_width)
                })
                .collect(),
        );
        let tap = cfg.touchpad_tap.unwrap_or(false);
        section(
            &mut rows,
            "TOUCHPAD · ANTIPPEN ZUM KLICKEN",
            input::TAP
                .iter()
                .map(|(id, on, label)| chip(id, label, *on == tap, c.cursor_size_width))
                .collect(),
        );
        let natural = cfg.touchpad_natural_scroll.unwrap_or(false);
        section(
            &mut rows,
            "TOUCHPAD · NATÜRLICHES SCROLLEN",
            input::NATURAL_SCROLL
                .iter()
                .map(|(id, on, label)| chip(id, label, *on == natural, c.cursor_size_width))
                .collect(),
        );
    }
    build_settings_group_page(
        ctx.content_w,
        ctx.content_h,
        "Tastatur und Maus",
        "Änderungen gelten sofort und bleiben nach einem Neustart erhalten.",
        Box::new(Container::column(c.option_gap, rows)),
    )
}
