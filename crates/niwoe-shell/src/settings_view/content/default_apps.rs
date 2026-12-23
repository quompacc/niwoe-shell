// The page "Default apps": a row per category with its program in a list.
// The sub page "All file types" does the same for single types.

fn build_default_apps_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    use crate::default_apps::{DefaultAppCategory, Subject};
    let page = ctx.default_apps;
    let Some(snapshot) = page.snapshot.as_ref() else {
        let reading = FormRow::new(t!("Reading apps"), "", None);
        return build_form_page(ctx, vec![form_card(ctx, "", [reading])]);
    };
    let mut cards = Vec::new();
    if !page.status.message.is_empty() {
        let message = FormRow::new(page.status.message.as_str(), "", None);
        cards.push(form_card(ctx, "", [message]));
    }
    if page.types {
        cards.push(form_card(
            ctx,
            "",
            [button_row(
                t!("All file types"),
                t!("A choice here applies to this one file type only."),
                "default-apps-back",
                t!("Back"),
            )],
        ));
        let types = snapshot.types.iter().take(DEFAULT_APP_TYPE_MAX).enumerate();
        let rows = types.flat_map(|(index, entry)| {
            // The type itself, unless it is the title already.
            let mime = (entry.label != entry.mime).then_some(entry.mime);
            default_app_rows(
                ctx,
                (default_apps_type_id(index), Subject::Type(index)),
                (&entry.label, mime),
                entry.category,
                &entry.assignment,
            )
        });
        cards.push(form_card(ctx, "", rows));
        return build_form_page(ctx, cards);
    }
    let groups = DefaultAppCategory::ALL.iter().zip(&snapshot.groups);
    let rows = groups.enumerate().flat_map(|(index, (category, assignment))| {
        default_app_rows(
            ctx,
            (default_apps_group_id(index), Subject::Group(*category)),
            (category.label(), None),
            *category,
            assignment,
        )
    });
    cards.push(form_card(ctx, "", rows));
    let ready = !page.status.busy;
    let button = |id, label: &'static str| {
        Box::new(FormButton {
            id: ready.then_some(id),
            label: label.into(),
            primary: false,
        }) as Box<dyn Widget>
    };
    cards.push(form_card(
        ctx,
        "",
        [
            FormRow::new(
                t!("All file types"),
                t!("Choose an app for a single file type."),
                Some(button("default-apps-types", t!("Show"))),
            ),
            FormRow::new(
                t!("Reset to defaults"),
                t!("Your choices are dropped, NIWOE's apply again."),
                Some(button("default-apps-reset", t!("Reset"))),
            ),
        ],
    ));
    build_form_page(ctx, cards)
}

/// What opens a category or type: a list of the programs for it, or the way
/// to the store when there is none.
fn default_app_rows(
    ctx: &SettingsContentContext<'_>,
    (id, subject): (Option<&'static str>, crate::default_apps::Subject),
    (title, mime): (&str, Option<&str>),
    category: crate::default_apps::DefaultAppCategory,
    assignment: &crate::default_apps::Assignment,
) -> Vec<FormRow> {
    let page = ctx.default_apps;
    let ready = !page.status.busy;
    let store = crate::default_apps::DefaultAppCategory::ALL
        .iter()
        .position(|other| *other == category)
        .and_then(default_apps_store_id);
    // The program's own icon, else what the category is about.
    let own = assignment.current().zip(page.snapshot.as_ref());
    let icon = own.and_then(|(program, snapshot)| snapshot.icon(program));
    let icon = icon.or_else(|| {
        niwoe_ui::effect::symbol_icon(
            category.symbol(),
            ctx.pal.accent,
            niwoe_tokens::Controls::SYMBOL_SIZE,
        )
    });
    let with_mime = |text: &str| match mime {
        Some(mime) => format!("{text} · {mime}"),
        None => text.to_string(),
    };
    let row = |note: String, control| FormRow::new(title, note, Some(control)).with_icon(icon);
    let (Some(program), Some(origin), Some(id)) = (assignment.current(), assignment.origin, id)
    else {
        let button = FormButton {
            id: store.filter(|_| ready),
            label: t!("Store").into(),
            primary: false,
        };
        return vec![row(with_mime(t!("No app installed")), Box::new(button))];
    };
    let open = page.open == Some(subject);
    let control = Box::new(DropDown::new(id, &program.name, open));
    let mut rows = vec![row(with_mime(origin.label()), control)];
    if open && ready {
        let programs = assignment.programs.iter().enumerate();
        let programs = programs.filter_map(|(index, other)| {
            let id = default_apps_choice_id(index)?;
            Some(ListOption::new(id, &other.name, other.id == program.id))
        });
        // The store is a way out of the list, not one of the choices.
        let store = store.map(|id| ListOption::new(id, category.store_link(), false));
        rows.push(FormRow::list(programs.chain(store)));
    }
    rows
}
