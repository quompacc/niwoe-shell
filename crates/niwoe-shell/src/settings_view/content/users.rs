fn build_users_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    let rows = match ctx.user_accounts {
        crate::users::UserState::Loading => vec![FormRow::new(t!("Loading accounts"), "", None)],
        crate::users::UserState::Unavailable => vec![FormRow::new(
            t!("Account list unavailable"),
            t!("The local accounts could not be read."),
            None,
        )],
        crate::users::UserState::Ready(accounts) => accounts
            .rows()
            .into_iter()
            .map(|(label, value)| fact_row(label, &value))
            .collect(),
    };
    build_form_page(ctx, vec![form_card(ctx, "", rows)])
}
