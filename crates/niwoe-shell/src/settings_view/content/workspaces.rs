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

fn workspace_button(id: &'static str, label: &str, width: i32, disabled: bool) -> Box<dyn Widget> {
    default_apps_button(id, label, width, disabled)
}

/// Programs on one page of the details: what is left below the buttons,
/// the name and the programs already given.
pub(crate) fn workspace_page_slots(content_height: u32, assigned: usize) -> usize {
    let c = SETTINGS_CHROME;
    let reserved = 3 * niwoe_tokens::Controls::MIN_HEIGHT + 5 * c.option_gap;
    settings_group_rows(content_height, reserved, niwoe_tokens::Controls::TEXT_PAIR_HEIGHT)
        .saturating_sub(assigned + 1)
        .max(2)
}

fn build_workspaces_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    let view = ctx.workspaces;
    let body = match view.open.filter(|i| *i < view.list.len()) {
        Some(index) => workspace_details(ctx, index),
        None => workspace_overview(ctx),
    };
    build_settings_group_page(
        ctx.content_w,
        ctx.content_h,
        t!("Workspaces"),
        t!("Named workspaces always stay, even when empty. Assigned apps always open on their workspace."),
        body,
    )
}

fn workspace_overview(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    let c = SETTINGS_CHROME;
    let row_w = settings_group_inner_width(ctx.content_w);
    let list = ctx.workspaces.list;
    let mut rows: Vec<Box<dyn Widget>> = vec![workspace_button(
        "workspace-add",
        t!("Add workspace"),
        row_w,
        list.len() >= crate::workspace_settings::MAX,
    )];
    if list.is_empty() {
        rows.push(settings_text_row(
            t!("No named workspaces yet"),
            t!("niri creates workspaces as needed and removes empty ones."),
            row_w,
            None,
            false,
            Some(niwoe_ui::effect::Symbol::Workspace),
            None,
            ctx.pal,
        ));
    }
    for (index, workspace) in list.iter().enumerate() {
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
        let subtitle = if names.is_empty() {
            t!("No app assigned").to_string()
        } else {
            names.join(", ")
        };
        let mut row = niwoe_ui::widget::TextRow::new(
            format!("{} · {}", index + 1, workspace.name),
            subtitle,
            row_w,
        );
        row.id = workspace_open_id(index);
        row.leading = match crate::workspace_settings::icon_of(list, ctx.all_apps, &workspace.name) {
            Some(icon) => workspace_app_icon(ctx, Some(&icon)),
            None => niwoe_ui::effect::symbol_icon(
                niwoe_ui::effect::Symbol::Workspace,
                ctx.pal.text_dim,
                niwoe_tokens::Controls::SYMBOL_SIZE,
            ),
        };
        row.trailing = niwoe_ui::effect::symbol_icon(
            niwoe_ui::effect::Symbol::ArrowRight,
            ctx.pal.text_dim,
            niwoe_tokens::Controls::SYMBOL_SIZE,
        );
        rows.push(Box::new(row));
    }
    Box::new(Container::column(c.option_gap, rows))
}

fn workspace_details(ctx: &SettingsContentContext<'_>, index: usize) -> Box<dyn Widget> {
    let c = SETTINGS_CHROME;
    let row_w = settings_group_inner_width(ctx.content_w);
    let view = ctx.workspaces;
    let workspace = &view.list[index];
    let mut rows: Vec<Box<dyn Widget>> = vec![workspace_button(
        "workspace-back",
        t!("Back to the overview"),
        row_w,
        false,
    )];

    // Name, position, removal.
    let third = (row_w - 2 * c.option_gap) / 3;
    rows.push(Box::new(Container::row(
        c.option_gap,
        vec![
            workspace_button("workspace-rename", t!("Rename"), third, view.rename.is_some()),
            workspace_button("workspace-up", t!("Move forward"), third, index == 0),
            workspace_button("workspace-delete", t!("Delete"), third, false),
        ],
    )));
    let (title, subtitle) = match view.rename {
        Some(typed) => (
            format!("{} · {typed}|", index + 1),
            t!("Type a new name · Enter saves · Esc cancels"),
        ),
        None => (
            format!("{} · {}", index + 1, workspace.name),
            t!("Name in the panel and for niri"),
        ),
    };
    rows.push(settings_text_row(
        title,
        subtitle,
        row_w,
        None,
        view.rename.is_some(),
        Some(niwoe_ui::effect::Symbol::Workspace),
        None,
        ctx.pal,
    ));

    // The programs on it: a click takes one off.
    for (n, assigned) in workspace.apps.iter().enumerate() {
        let app = ctx.all_apps.iter().find(|a| a.desktop_id == assigned.desktop_id);
        let mut row = niwoe_ui::widget::TextRow::new(
            app.map_or(assigned.app_id.as_str(), |a| a.name.as_str()),
            t!("Always opens here · Click to remove it"),
            row_w,
        );
        row.id = workspace_unassign_id(n);
        row.selected = true;
        row.leading = workspace_app_icon(ctx, app.and_then(|a| a.icon_name.as_deref()));
        row.trailing = niwoe_ui::effect::symbol_icon(
            niwoe_ui::effect::Symbol::Check,
            ctx.pal.text_dim,
            niwoe_tokens::Controls::SYMBOL_SIZE,
        );
        rows.push(Box::new(row));
    }

    // Programs to give it, a page at a time.
    let full = workspace.apps.len() >= crate::workspace_settings::MAX_APPS;
    let candidates = crate::workspace_settings::candidates(view.list, index, ctx.all_apps);
    let slots = workspace_page_slots(ctx.content_h, workspace.apps.len());
    if candidates.is_empty() {
        return Box::new(Container::column(c.option_gap, rows));
    }
    let pages = candidates.len().div_ceil(slots);
    let page = view.page.min(pages - 1);
    for (n, app) in candidates.iter().enumerate().skip(page * slots).take(slots) {
        let subtitle = match crate::workspace_settings::home_of(view.list, &app.desktop_id) {
            Some(home) => t!("Opens on “{home}” · Bring it here", home = home),
            None => t!("Open here").to_string(),
        };
        let mut row = niwoe_ui::widget::TextRow::new(app.name.as_str(), subtitle, row_w);
        row.id = (!full).then(|| workspace_assign_id(n)).flatten();
        row.leading = workspace_app_icon(ctx, app.icon_name.as_deref());
        rows.push(Box::new(row));
    }
    let count = candidates.len();
    rows.push(Box::new(Container::row(
        c.option_gap,
        vec![
            workspace_button("workspace-previous", t!("Previous"), c.wallpaper_control_width, page == 0),
            workspace_button(
                "workspace-next",
                t!("Next"),
                c.wallpaper_control_width,
                page + 1 >= pages,
            ),
            Box::new(SettingsPageLabel {
                label: if full {
                    t!("Page {page} of {pages} · at most {max} apps", page = page + 1, pages = pages, max = crate::workspace_settings::MAX_APPS)
                } else {
                    t!("Page {page} of {pages} · {count} apps", page = page + 1, pages = pages, count = count)
                },
                width: (row_w - c.wallpaper_control_width * 2 - c.option_gap * 2).max(0),
            }),
        ],
    )));
    Box::new(Container::column(c.option_gap, rows))
}
