fn build_language_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    let choices = LANGUAGE_OPTIONS
        .iter()
        .map(|(id, language, label)| (*id, niwoe_i18n::tr(label), *language == ctx.language));
    let rows = list_rows(
        ctx,
        LIST_LANGUAGE,
        (
            t!("Language of NIWOE"),
            t!("Other apps and the login use the system's language."),
        ),
        "",
        choices,
    );
    build_form_page(ctx, vec![form_card(ctx, "", rows)])
}
