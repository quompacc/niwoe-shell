fn build_users_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    let row_w = settings_group_inner_width(ctx.content_w);
    let values = match ctx.user_accounts {
        crate::users::UserState::Loading => vec![(
            t!("Loading accounts").into(),
            t!("Reading the list of local accounts.").into(),
        )],
        crate::users::UserState::Unavailable => vec![(
            t!("Account list unavailable").into(),
            t!("The local accounts could not be read.").into(),
        )],
        crate::users::UserState::Ready(accounts) => accounts.rows(),
    };
    build_settings_group_page(
        ctx.content_w,
        ctx.content_h,
        t!("Local accounts"),
        t!("The signed-in account and other local users."),
        readonly_settings_rows(values, row_w, Some(niwoe_ui::effect::Symbol::User), ctx.pal),
    )
}
