/// Larger text, high contrast and the magnifier.
fn build_accessibility_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    use crate::access_settings::{self as access, AccessAction};
    let sizes = access::TEXT_SIZES.iter().map(|(id, action, label)| {
        let chosen = *action == AccessAction::TextSize(ctx.access.text_percent);
        (*id, niwoe_i18n::tr(label), chosen)
    });
    let size_note: std::borrow::Cow<'static, str> =
        if ctx.shell_percent < ctx.access.text_percent {
            t!(
                "For programs. NIWOE stays at {percent} %, for lack of room.",
                percent = ctx.shell_percent
            )
            .into()
        } else {
            t!("For NIWOE and programs.").into()
        };
    let contrast = access::HIGH_CONTRAST
        .map(|(id, action, label)| (id, action == AccessAction::HighContrast(true), label));
    let [(magnify, _, try_it)] = access::MAGNIFIER;
    let rows = [
        segment_row(t!("Text size"), size_note, sizes),
        switch_row(
            t!("High contrast"),
            t!("Black and white with clear outlines, without see-through glass."),
            &contrast,
            ctx.access.high_contrast,
        ),
        button_row(
            t!("Magnifier"),
            t!("Super + Alt + Plus enlarges a still picture, Esc ends."),
            magnify,
            niwoe_i18n::tr(try_it),
        ),
    ];
    build_form_page(ctx, vec![form_card(ctx, "", rows)])
}
