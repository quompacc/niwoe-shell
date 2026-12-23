/// What happens without input. The session's own actions (lock, restart, …)
/// are in the panel's menu.
fn build_power_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    let times = IDLE_TIMEOUT_OPTIONS
        .iter()
        .map(|(secs, id, label)| (*id, niwoe_i18n::tr(label), *secs == ctx.idle_timeout_secs));
    let mut rows = list_rows(ctx, LIST_IDLE, (t!("Turn off the screen after"), ""),
        "", times);
    rows.push(switch_row(
        t!("Lock at the same time"),
        t!("The password is needed to go on."),
        &LOCK_ON_IDLE_OPTIONS,
        ctx.lock_on_idle,
    ));
    build_form_page(ctx, vec![form_card(ctx, t!("Without input"), rows)])
}
