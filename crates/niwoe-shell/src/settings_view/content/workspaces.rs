// ─── t!("Workspaces") page ──────────────────────────────────────────────────

/// Widget ids `<prefix><n>` for `count` rows, made once.
fn indexed_ids(cell: &'static std::sync::OnceLock<Vec<&'static str>>, prefix: &str, count: usize, n: usize) -> Option<&'static str> {
    cell.get_or_init(|| {
        (0..count)
            .map(|i| Box::leak(format!("{prefix}{i}").into_boxed_str()) as &'static str)
            .collect()
    })
    .get(n)
    .copied()
}

fn workspace_open_id(n: usize) -> Option<&'static str> {
    static IDS: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    indexed_ids(&IDS, crate::workspace_settings::OPEN_PREFIX, crate::workspace_settings::MAX, n)
}

fn workspace_button(id: &'static str, label: &'static str, enabled: bool) -> Box<dyn Widget> {
    Box::new(FormButton {
        id: enabled.then_some(id),
        label: label.into(),
        primary: false,
    })
}

fn build_workspaces_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    let view = ctx.workspaces;
    let cards = match view.open.filter(|i| *i < view.list.len()) {
        Some(index) => workspace_details(ctx, index),
        None => workspace_overview(ctx),
    };
    build_form_page(ctx, cards)
}

fn workspace_overview(ctx: &SettingsContentContext<'_>) -> Vec<FormCard> {
    let list = ctx.workspaces.list;
    let add = FormRow::new(
        t!("New workspace"),
        t!("It stays even when empty."),
        Some(workspace_button(
            "workspace-add",
            t!("Add"),
            list.len() < crate::workspace_settings::MAX,
        )),
    );
    let mut cards = Vec::new();
    let rows = list.iter().enumerate().map(|(index, workspace)| {
        let mut controls: Vec<Box<dyn Widget>> = Vec::new();
        if list.len() > 1 {
            if let Some(id) = crate::workspace_settings::GRIP_IDS.get(index) {
                controls.push(Box::new(Grip { id }));
            }
        }
        controls.push(Box::new(FormButton {
            id: workspace_open_id(index),
            label: t!("Edit").into(),
            primary: false,
        }));
        let form = niwoe_tokens::Form::DEFAULT;
        let width = form.segments_height + SETTINGS_CHROME.option_gap + form.control_width;
        let controls = side_by_side(width, form.segments_height, controls);
        let title = format!("{} · {}", index + 1, workspace.name);
        FormRow::new(title, "", Some(controls)).with_icon(workspace_symbol(ctx))
    });
    if !list.is_empty() {
        cards.push(form_card(ctx, "", rows));
    }
    cards.push(form_card(ctx, "", [add]));
    cards
}

fn workspace_symbol(ctx: &SettingsContentContext<'_>) -> Option<std::sync::Arc<Pixmap>> {
    niwoe_ui::effect::symbol_icon(
        niwoe_ui::effect::Symbol::Workspace,
        ctx.pal.text_dim,
        niwoe_tokens::Controls::SYMBOL_SIZE,
    )
}

fn workspace_details(ctx: &SettingsContentContext<'_>, index: usize) -> Vec<FormCard> {
    let view = ctx.workspaces;
    let workspace = &view.list[index];
    let (name, note) = match view.rename {
        Some(typed) => (
            format!("{typed}|"),
            t!("Name in the panel and for niri"),
        ),
        None => (workspace.name.clone(), t!("Name in the panel and for niri")),
    };
    let rename = workspace_button("workspace-rename", t!("Rename"), view.rename.is_none());
    let delete = if view.deleting {
        FormRow::new(
            t!("Really delete?"),
            t!("Its windows stay open."),
            Some(two_buttons([
                // Not where the first click was: a double click asks too.
                ("workspace-delete-now", t!("Delete"), false),
                ("workspace-keep", t!("Cancel"), true),
            ])),
        )
    } else {
        FormRow::new(
            t!("Delete this workspace"),
            t!("Its windows stay open."),
            Some(workspace_button("workspace-delete", t!("Delete"), true)),
        )
    };
    vec![
        form_card(
            ctx,
            "",
            [FormRow::new(
                t!("Workspace {number}", number = index + 1),
                "",
                Some(workspace_button("workspace-back", t!("Back"), true)),
            )
            .with_icon(workspace_symbol(ctx))],
        ),
        form_card(
            ctx,
            "",
            [
                FormRow::new(name, note, Some(rename)),
                delete,
            ],
        ),
    ]
}
