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

fn workspace_unassign_id(n: usize) -> Option<&'static str> {
    static IDS: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    indexed_ids(&IDS, crate::workspace_settings::UNASSIGN_PREFIX, crate::workspace_settings::MAX_APPS, n)
}

fn workspace_assign_id(n: usize) -> Option<&'static str> {
    static IDS: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    indexed_ids(&IDS, crate::workspace_settings::ASSIGN_PREFIX, crate::workspace_settings::MAX_CANDIDATES, n)
}

/// A program's icon for a row, or the neutral program symbol.
fn workspace_app_icon(ctx: &SettingsContentContext<'_>, icon: Option<&str>) -> Option<std::sync::Arc<Pixmap>> {
    icon.and_then(|name| {
        crate::output_scale::icon(ctx.icon_cache, name, niwoe_tokens::Controls::SYMBOL_SIZE)
    })
        .map(std::sync::Arc::new)
        .or_else(|| {
            niwoe_ui::effect::symbol_icon(
                niwoe_ui::effect::Symbol::App,
                ctx.pal.text_dim,
                niwoe_tokens::Controls::SYMBOL_SIZE,
            )
        })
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
        t!("It stays even when empty. Apps from the Hub and the bar open there; files open where you are."),
        Some(workspace_button(
            "workspace-add",
            t!("Add"),
            list.len() < crate::workspace_settings::MAX,
        )),
    );
    let mut cards = Vec::new();
    let bar = ctx.workspaces.bar;
    let compact = crate::bar_place::compact();
    let shows = bar.shows == Some(niwoe_config::TaskbarShows::Workspaces);
    if compact {
        cards.push(form_card(ctx, "", [workspace_bar_row(shows)]));
    }
    let rows = list.iter().enumerate().map(|(index, workspace)| {
        let names: Vec<&str> = workspace
            .apps
            .iter()
            .map(|a| {
                ctx.all_apps
                    .iter()
                    .find(|app| app.desktop_id == a.desktop_id)
                    .map_or(a.app_id.as_str(), |app| app.name.as_str())
            })
            .collect();
        let note = if names.is_empty() {
            t!("No app assigned").to_string()
        } else {
            names.join(", ")
        };
        let icon = match crate::workspace_settings::icon_of(list, ctx.all_apps, &workspace.name) {
            Some(icon) => workspace_app_icon(ctx, Some(&icon)),
            None => workspace_symbol(ctx),
        };
        let icon = if compact && shows {
            niwoe_ui::effect::symbol_icon(
                crate::workspace_bar::symbol_of(workspace),
                ctx.pal.text,
                niwoe_tokens::Controls::SYMBOL_SIZE,
            )
        } else {
            icon
        };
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
        FormRow::new(title, note, Some(controls)).with_icon(icon)
    });
    if !list.is_empty() {
        let heading = if compact && shows {
            t!("In the panel, from left to right")
        } else {
            ""
        };
        cards.push(form_card(ctx, heading, rows));
    }
    cards.push(form_card(ctx, "", [add]));
    if compact && shows {
        cards.push(form_card(ctx, t!("Behaviour"), workspace_behaviour(bar)));
    }
    cards
}

fn workspace_bar_row(shows: bool) -> FormRow {
    segment_row(
        t!("Panel shows"),
        if shows {
            t!("Each workspace has its symbol and its apps.")
        } else {
            t!("Pinned and open apps, one symbol each.")
        },
        [
            ("workspace-bar-workspaces", t!("Workspaces"), shows),
            ("workspace-bar-programs", t!("Apps"), !shows),
        ],
    )
}

fn workspace_behaviour(bar: niwoe_config::WorkspaceBar) -> [FormRow; 3] {
    [
        segment_row(
            t!("Click on an empty workspace"),
            if bar.start_empty {
                t!("Starts the first app of the workspace.")
            } else {
                t!("Goes there and starts nothing.")
            },
            [
                ("workspace-empty-start", t!("Start app"), bar.start_empty),
                ("workspace-empty-go", t!("Only switch"), !bar.start_empty),
            ],
        ),
        segment_row(
            t!("Apps without a workspace"),
            if bar.others_free {
                t!("Start on a free workspace, which goes when it is empty.")
            } else {
                t!("Start on the workspace you are on.")
            },
            [
                ("workspace-others-free", t!("Free workspace"), bar.others_free),
                ("workspace-others-here", t!("Right here"), !bar.others_free),
            ],
        ),
        segment_row(
            t!("Workspace on the other display"),
            if bar.fetch {
                t!("A click brings it to the display you clicked on.")
            } else {
                t!("A click takes you to the display it is on.")
            },
            [
                ("workspace-away-fetch", t!("Bring here"), bar.fetch),
                ("workspace-away-go", t!("Go there"), !bar.fetch),
            ],
        ),
    ]
}

/// The symbols to choose from, the chosen one marked.
fn workspace_symbols(workspace: &niwoe_config::WorkspaceConfig) -> FormRow {
    let form = niwoe_tokens::Form::DEFAULT;
    let now = crate::workspace_bar::symbol_of(workspace);
    let ids = crate::workspace_settings::SYMBOL_IDS;
    let choices = crate::workspace_bar::SYMBOLS.iter().zip(ids);
    let buttons: Vec<Box<dyn Widget>> = choices
        .map(|((_, symbol), id)| {
            Box::new(SymbolButton {
                id,
                symbol: *symbol,
                chosen: *symbol == now,
            }) as Box<dyn Widget>
        })
        .collect();
    let count = buttons.len() as i32;
    let width = count * form.segments_height + (count - 1) * SETTINGS_CHROME.option_gap;
    let row = side_by_side(width, form.segments_height, buttons);
    FormRow::new(t!("Symbol"), "", Some(row))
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
            t!("Type a new name · Enter saves · Esc cancels"),
        ),
        None => (workspace.name.clone(), t!("Name in the panel and for niri")),
    };
    let rename = workspace_button("workspace-rename", t!("Rename"), view.rename.is_none());
    let delete = if view.deleting {
        FormRow::new(
            t!("Really delete?"),
            t!("The name and its apps are gone, windows stay open."),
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
    let mut cards = vec![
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
                workspace_symbols(workspace),
                delete,
            ],
        ),
    ];
    let row = |title: &str, note: String, icon, id, label: &'static str| {
        let button = FormButton {
            id,
            label: label.into(),
            primary: false,
        };
        FormRow::new(title, note, Some(Box::new(button))).with_icon(workspace_app_icon(ctx, icon))
    };
    if !workspace.apps.is_empty() {
        let rows = workspace.apps.iter().enumerate().map(|(n, assigned)| {
            let app = ctx
                .all_apps
                .iter()
                .find(|a| a.desktop_id == assigned.desktop_id);
            let title = app.map_or(assigned.app_id.as_str(), |a| a.name.as_str());
            let icon = app.and_then(|a| a.icon_name.as_deref());
            row(title, String::new(), icon, workspace_unassign_id(n), t!("Remove"))
        });
        cards.push(form_card(ctx, t!("Start here"), rows));
    }
    let full = workspace.apps.len() >= crate::workspace_settings::MAX_APPS;
    let candidates = crate::workspace_settings::candidates(view.list, index, ctx.all_apps);
    if full {
        let most = t!(
            "At most {max} apps fit on a workspace.",
            max = crate::workspace_settings::MAX_APPS
        );
        cards.push(form_card(ctx, "", [FormRow::new(most, "", None)]));
    } else if !candidates.is_empty() {
        let rows = candidates.iter().enumerate().map(|(n, app)| {
            let home = crate::workspace_settings::home_of(view.list, &app.desktop_id);
            let note = home.map_or(String::new(), |home| t!("Now on “{home}”", home = home));
            let icon = app.icon_name.as_deref();
            row(&app.name, note, icon, workspace_assign_id(n), t!("Open here"))
        });
        cards.push(form_card(ctx, t!("More apps"), rows));
    }
    cards
}
