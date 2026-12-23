/// The floating bar with room between the windows, or the taskbar with the
/// windows edge to edge.
fn build_layout_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    use niwoe_config::DesktopLayout;
    let now = crate::bar_place::layout();
    let compact = now.is_compact();
    let mut rows = vec![segment_row(
        t!("Panel"),
        if compact {
            t!("At the bottom with your apps as symbols.")
        } else {
            t!("At the top in three parts, room between the windows.")
        },
        [
            ("layout-floating", t!("Floating"), !compact),
            ("layout-compact", t!("Compact"), compact),
        ],
    )];
    if compact {
        let free = now == DesktopLayout::CompactFree;
        rows.push(segment_row(
            t!("Windows"),
            if free {
                t!("On top of each other; drag them by the title bar.")
            } else {
                t!("Edge to edge, a new one opens beside the others.")
            },
            [
                ("layout-tiled", t!("Side by side"), !free),
                ("layout-free", t!("Free"), free),
            ],
        ));
    }
    build_form_page(ctx, vec![form_card(ctx, "", rows)])
}
