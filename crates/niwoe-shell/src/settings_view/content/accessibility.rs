/// Larger text, high contrast and the magnifier.
fn build_accessibility_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    use crate::access_settings::{self as access, AccessAction};
    let c = SETTINGS_CHROME;
    let row_w = settings_group_inner_width(ctx.content_w);
    let chip = |id: &'static str, label: &str, selected: bool| {
        Box::new(SettingsControl {
            id: Some(id),
            kind: niwoe_ui::widget::ComponentKind::Chip,
            disabled: false,
            label: label.into(),
            selected,
            width: c.cursor_size_width,
        }) as Box<dyn Widget>
    };
    let section = |text, pad_top| {
        Box::new(SidebarSectionLabel {
            text,
            width: row_w,
            pad_top,
        }) as Box<dyn Widget>
    };
    let note = |text: String| {
        Box::new(SettingsPageLabel {
            label: text,
            width: row_w,
        }) as Box<dyn Widget>
    };
    let chosen = |action: AccessAction| match action {
        AccessAction::TextSize(percent) => percent == ctx.access.text_percent,
        AccessAction::HighContrast(on) => on == ctx.access.high_contrast,
        AccessAction::Magnify => false,
    };
    let chips = |options: &[(&'static str, AccessAction, &'static str)]| {
        let chips = options
            .iter()
            .map(|(id, action, label)| chip(id, niwoe_i18n::tr(label), chosen(*action)))
            .collect();
        Box::new(Container::row(c.option_gap, chips)) as Box<dyn Widget>
    };
    let size_note = if ctx.shell_percent < ctx.access.text_percent {
        t!(
            "For programs. NIWOE stays at {percent} %, the smallest monitor has no more room.",
            percent = ctx.shell_percent
        )
    } else {
        t!("For NIWOE and programs. Open programs follow at once or on their next start.").to_string()
    };
    let section_gap = niwoe_tokens::Spacing::DEFAULT.sm;
    let rows = vec![
        section(t!("TEXT SIZE"), 0),
        chips(&access::TEXT_SIZES),
        note(size_note),
        section(t!("HIGH CONTRAST"), section_gap),
        chips(&access::HIGH_CONTRAST),
        note(t!("Black and white with clear outlines, without see-through glass.").to_string()),
        section(t!("MAGNIFIER"), section_gap),
        chips(&access::MAGNIFIER),
        note(t!("Super + Alt + Plus enlarges a still picture. Wheel: size, Esc: end.").to_string()),
    ];
    build_settings_group_page(
        ctx.content_w,
        ctx.content_h,
        t!("Easier to see"),
        t!("Changes take effect at once and are kept after a restart."),
        Box::new(Container::column(c.option_gap, rows)),
    )
}
