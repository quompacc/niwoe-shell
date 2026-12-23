/// The floating bar with room between the windows, or the taskbar with the
/// windows edge to edge.
fn build_layout_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    use niwoe_config::DesktopLayout;
    let c = SETTINGS_CHROME;
    let row_w = settings_group_inner_width(ctx.content_w);
    let now = crate::bar_place::layout();
    let chip = |id: &'static str, label: &str, layout: DesktopLayout| {
        Box::new(SettingsControl {
            id: Some(id),
            kind: niwoe_ui::widget::ComponentKind::Chip,
            disabled: false,
            label: label.into(),
            selected: layout == now,
            width: c.cursor_size_width,
        }) as Box<dyn Widget>
    };
    let note = |text: &str| {
        Box::new(SettingsPageLabel {
            label: text.into(),
            width: row_w,
        }) as Box<dyn Widget>
    };
    let chips = vec![
        chip("layout-floating", t!("Floating"), DesktopLayout::Floating),
        chip("layout-compact", t!("Compact"), DesktopLayout::Compact),
    ];
    let mut rows = vec![Box::new(Container::row(c.option_gap, chips)) as Box<dyn Widget>];
    match now {
        DesktopLayout::Floating => {
            rows.push(note(t!("Bar at the top in three parts, room between the windows.")));
        }
        DesktopLayout::Compact => {
            rows.push(note(t!("Taskbar at the bottom, windows edge to edge without gaps.")));
            rows.push(note(t!("Right click on a program in the taskbar: pin, unpin, close.")));
        }
    }
    build_settings_group_page(
        ctx.content_w,
        ctx.content_h,
        t!("How the desktop is laid out"),
        t!("Changes take effect at once and are kept after a restart."),
        Box::new(Container::column(c.option_gap, rows)),
    )
}
