/// The floating bar with room between the windows, or the taskbar with the
/// windows edge to edge.
fn build_layout_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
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
    // niri knows the choice only with the taskbar.
    if compact || crate::session_env::on_niwoe() {
        let free = crate::bar_place::windows_lie_free();
        rows.push(segment_row(
            t!("Windows"),
            if free {
                t!("On top of each other; drag them by the title bar.")
            } else {
                t!("With a narrow gap, a new one opens beside the others.")
            },
            [
                ("layout-tiled", t!("Side by side"), !free),
                ("layout-free", t!("Free"), free),
            ],
        ));
    }
    let mut cards = vec![form_card(ctx, "", rows)];
    if !ctx.panel.error.is_empty() {
        let error = FormRow::new(
            t!("The panel could not be saved"),
            ctx.panel.error.clone(),
            None,
        );
        cards.push(form_card(ctx, "", [error]));
    }
    let heading = t!("In the panel, from left to right");
    cards.push(form_card(ctx, heading, panel_part_rows(&ctx.panel.modules)));
    build_form_page(ctx, cards)
}

/// What the panel shows in its order, to be dragged, then what it does not.
fn panel_part_rows(
    shown: &[niwoe_config::panel_preferences::PanelModule],
) -> impl Iterator<Item = FormRow> + '_ {
    use crate::control_center::panel_modules::{texts, GRIP_IDS, MODULES, SWITCH_IDS};
    let form = niwoe_tokens::Form::DEFAULT;
    let hidden = MODULES.iter().filter(|module| !shown.contains(module));
    shown.iter().chain(hidden).map(move |module| {
        let index = MODULES.iter().position(|other| other == module);
        let index = index.unwrap_or_default();
        let on = shown.contains(module);
        let mut controls: Vec<Box<dyn Widget>> = Vec::new();
        if on && shown.len() > 1 {
            controls.push(Box::new(Grip {
                id: GRIP_IDS[index],
            }));
        }
        // One action for both ways.
        controls.push(Box::new(Switch {
            on,
            ids: [SWITCH_IDS[index]; 2],
        }));
        let width = form.segments_height + SETTINGS_CHROME.option_gap + form.switch_width;
        let (title, note) = texts(*module);
        let controls = side_by_side(width, form.segments_height, controls);
        FormRow::new(title, note, Some(controls))
    })
}
