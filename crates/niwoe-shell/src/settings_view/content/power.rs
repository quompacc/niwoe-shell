fn build_power_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    let c = SETTINGS_CHROME;
    let row_w = settings_group_inner_width(ctx.content_w);
    let idle_chips = IDLE_TIMEOUT_OPTIONS
        .iter()
        .map(|(secs, id, label)| {
            Box::new(SettingsControl {
                id: Some(id),
                kind: niwoe_ui::widget::ComponentKind::Chip,
                disabled: false,
                label: niwoe_i18n::tr(label).into(),
                selected: *secs == ctx.idle_timeout_secs,
                width: c.volume_preset_width,
            }) as Box<dyn Widget>
        })
        .collect();
    let lock_chips = LOCK_ON_IDLE_OPTIONS
        .iter()
        .map(|(id, lock, label)| {
            Box::new(SettingsControl {
                id: Some(id),
                kind: niwoe_ui::widget::ComponentKind::Chip,
                disabled: false,
                label: niwoe_i18n::tr(label).into(),
                selected: *lock == ctx.lock_on_idle,
                width: c.volume_preset_width,
            }) as Box<dyn Widget>
        })
        .collect();
    // The densest page: its sections sit closer together than elsewhere so
    // that everything fits the fixed card on the minimum canvas.
    let section_gap = niwoe_tokens::Spacing::DEFAULT.sm;
    let mut rows: Vec<Box<dyn Widget>> = vec![
        Box::new(SidebarSectionLabel {
            text: t!("TURN OFF SCREEN WHEN IDLE"),
            width: row_w,
            pad_top: 0,
        }),
        Box::new(Container::row(c.option_gap, idle_chips)),
        Box::new(SidebarSectionLabel {
            text: t!("LOCK WHEN IDLE"),
            width: row_w,
            pad_top: section_gap,
        }),
        Box::new(Container::row(c.option_gap, lock_chips)),
        Box::new(SidebarSectionLabel {
            text: t!("SESSION"),
            width: row_w,
            pad_top: section_gap,
        }),
    ];
    let armed = ctx
        .armed_power
        .filter(|(_, elapsed)| {
            elapsed.is_finite()
                && *elapsed >= 0.0
                && *elapsed * 1000.0 < crate::POWER_ARM_TIMEOUT_MS as f32
        })
        .map(|(id, _)| id);
    // Two columns: five full-width rows no longer fit the minimum canvas
    // once the page also carries "Sperren im Leerlauf". Same actions, order
    // and dispatcher as the status menu; sleep only when logind offers it.
    let cell_w = (row_w - c.option_gap) / 2;
    let shown: Vec<_> = SESSION_ACTIONS
        .iter()
        .filter(|(id, _, _)| *id != "power-sleep" || ctx.can_suspend)
        .collect();
    for pair in shown.chunks(2) {
        let cells = pair
            .iter()
            .map(|(id, label, symbol)| {
                let pending = *id == "power-restart" && ctx.restart_pending;
                power_action_row(id, niwoe_i18n::tr(label), *symbol, armed, pending, cell_w, ctx.pal)
            })
            .collect();
        rows.push(Box::new(Container::row(c.option_gap, cells)));
    }
    build_settings_group_page(
        ctx.content_w,
        ctx.content_h,
        t!("Idle and session"),
        t!("Session actions ask for confirmation. Selecting something else cancels it."),
        Box::new(Container::column(c.option_gap, rows)),
    )
}

/// What a session action's row says below its name. Lock runs at once,
/// the others want a second choice.
pub(crate) fn power_subtitle(id: &str, armed: bool, restart_pending: bool) -> &'static str {
    match (armed, restart_pending) {
        _ if id == "power-lock" => t!("Locks at once"),
        (true, _) => t!("Select again to confirm"),
        (false, true) => t!("A restart is pending"),
        (false, false) => t!("Select twice to run"),
    }
}

/// A session action; a restart that finishes an update says so in its
/// subtitle and lights its symbol, not by colour alone.
fn power_action_row(
    id: &'static str,
    label: &'static str,
    symbol: niwoe_ui::effect::Symbol,
    armed: Option<&str>,
    restart_pending: bool,
    width: i32,
    pal: &niwoe_ui::style::Palette,
) -> Box<dyn Widget> {
    let selected = armed == Some(id);
    let subtitle = power_subtitle(id, selected, restart_pending);
    let side = niwoe_tokens::Spacing::DEFAULT.xl as u32;
    let mut row = niwoe_ui::widget::TextRow::new(label, subtitle, width);
    row.id = Some(id);
    row.selected = selected;
    row.leading = niwoe_ui::effect::symbol_icon(
        symbol,
        if restart_pending {
            pal.accent
        } else if id == "power-off" {
            // Power off warns, as in the status menu.
            pal.error
        } else {
            pal.text_dim
        },
        side,
    );
    row.trailing = selected
        .then(|| niwoe_ui::effect::symbol_icon(niwoe_ui::effect::Symbol::Check, pal.accent, side))
        .flatten();
    Box::new(row)
}
