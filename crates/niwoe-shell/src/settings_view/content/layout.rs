/// The floating bar with room between the windows, or the taskbar with the
/// windows edge to edge.
fn build_layout_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    use niwoe_config::DesktopLayout;
    let c = SETTINGS_CHROME;
    let row_w = settings_group_inner_width(ctx.content_w);
    let now = crate::bar_place::layout();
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
    let note = |text: &str| {
        Box::new(SettingsPageLabel {
            label: text.into(),
            width: row_w,
        }) as Box<dyn Widget>
    };
    let chips = vec![
        chip("layout-floating", t!("Floating"), !now.is_compact()),
        chip("layout-compact", t!("Compact"), now.is_compact()),
    ];
    let mut rows = vec![Box::new(Container::row(c.option_gap, chips)) as Box<dyn Widget>];
    match now {
        DesktopLayout::Floating => {
            rows.push(note(t!("Bar at the top in three parts, room between the windows.")));
        }
        DesktopLayout::Compact | DesktopLayout::CompactFree => {
            let free = now == DesktopLayout::CompactFree;
            rows.push(note(t!("Taskbar at the bottom with your apps as symbols.")));
            let windows = vec![
                chip("layout-tiled", t!("Side by side"), !free),
                chip("layout-free", t!("Free"), free),
            ];
            rows.push(Box::new(Container::row(c.option_gap, windows)));
            rows.push(note(if free {
                t!("Windows lie on each other; drag them by the title bar or with Super and the mouse.")
            } else {
                t!("Windows edge to edge without gaps, a new one opens beside the others.")
            }));
            rows.push(note(t!("Click the active program in the taskbar to minimize it; right click shows more.")));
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
