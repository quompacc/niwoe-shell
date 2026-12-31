/// How the computer works and what happens without input. The session's
/// other actions (lock, restart, …) are in the panel's menu.
fn build_power_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    let mut cards = Vec::new();
    if let Some(current) = ctx.power.profile {
        let profiles = crate::power_profile::PowerProfile::ALL;
        let choices = PROFILE_IDS
            .into_iter()
            .zip(profiles)
            .map(|(id, profile)| (id, profile.label(), profile == current));
        let row = segment_row(t!("Power profile"), t!("Quiet and frugal, or as fast as it can."), choices);
        cards.push(form_card(ctx, "", [row]));
    }
    let times = |options: &'static [(Option<u64>, &'static str, &'static str)], now| {
        options
            .iter()
            .map(move |(secs, id, label)| (*id, niwoe_i18n::tr(label), *secs == now))
    };
    let mut rows = list_rows(ctx, LIST_IDLE, (t!("Turn off the screen after"), ""),
        "", times(IDLE_TIMEOUT_OPTIONS, ctx.idle_timeout_secs));
    rows.push(switch_row(
        t!("Lock at the same time"),
        t!("The password is needed to go on."),
        &LOCK_ON_IDLE_OPTIONS,
        ctx.lock_on_idle,
    ));
    if ctx.power.can_suspend {
        rows.extend(list_rows(ctx, LIST_SUSPEND,
            (t!("Sleep after"), t!("Films and running updates keep it awake.")),
            "", times(SUSPEND_OPTIONS, ctx.power.suspend_after)));
    }
    cards.push(form_card(ctx, t!("Without input"), rows));
    if ctx.power.can_suspend {
        let armed = ctx.armed_power.is_some_and(|(id, _)| id == "power-sleep");
        let label = if armed { t!("Confirm") } else { t!("Sleep") };
        let row = button_row(t!("Sleep now"), t!("Everything stays open. A key wakes the computer."), "power-sleep", label);
        cards.push(form_card(ctx, "", [row]));
    }
    build_form_page(ctx, cards)
}
