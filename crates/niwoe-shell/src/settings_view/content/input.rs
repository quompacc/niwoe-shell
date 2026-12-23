/// The keyboard; the mouse has the page "Mouse and touchpad".
fn build_input_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    use crate::input_settings as input;
    let cfg = ctx.input;
    let layouts = input::LAYOUTS.iter().map(|(id, code, label)| {
        let chosen = cfg.keyboard_layout.as_deref() == Some(*code);
        (*id, niwoe_i18n::tr(label), chosen)
    });
    let layout = list_rows(ctx, LIST_KEYBOARD, (t!("Keyboard layout"), ""), t!("Not set"), layouts);
    let delay = cfg.repeat_delay.unwrap_or(input::DEFAULT_REPEAT_DELAY);
    let rate = cfg.repeat_rate.unwrap_or(input::DEFAULT_REPEAT_RATE);
    let repeat = [
        segment_row(t!("Starts repeating after"), "", chosen(input::REPEAT_DELAYS, |v| v == delay)),
        segment_row(t!("Speed of repeating"), "", chosen(input::REPEAT_RATES, |v| v == rate)),
    ];
    build_form_page(
        ctx,
        vec![
            form_card(ctx, "", layout),
            form_card(ctx, t!("Holding a key down"), repeat),
        ],
    )
}

/// The choices of a table, with the one marked that `is` the current one.
fn chosen<T: Copy>(
    table: &'static [(&'static str, T, &'static str)],
    is: impl Fn(T) -> bool,
) -> impl Iterator<Item = (&'static str, &'static str, bool)> {
    table
        .iter()
        .map(move |(id, value, label)| (*id, niwoe_i18n::tr(label), is(*value)))
}
