// The page "Standard-Apps" (draft "Dateidialog", board 08): the nine
// categories in two columns, each with its program and who chose it; an
// open category shows its programs on a panel the width of the page. The
// sub page t!("All file types") lists the single types.

const DEFAULT_APPS_DESCRIPTION: &str = mark!("Applies to double clicks, “Open with” and links from apps. Your own choice takes precedence over NIWOE's default.");

/// The open panel with `choices` programs.
fn default_app_panel_height(choices: usize) -> i32 {
    DEFAULT_APP_PANEL_PAD * 2
        + DEFAULT_APP_ROW_H
        + choices as i32 * DEFAULT_APP_CHOICE_H
        + DEFAULT_APP_FOOTER_H
}

/// Programs of the open category or type per page: what fits below the
/// overview's other rows (`sub_page`: the panel stands alone).
pub(crate) fn default_apps_choice_slots(content_h: u32, sub_page: bool) -> usize {
    let body = settings_group_body_height(content_h) as i32;
    let rows = if sub_page {
        0
    } else {
        // The other categories in pairs.
        (crate::default_apps::DefaultAppCategory::ALL.len() - 1).div_ceil(2) as i32
    };
    let free = body - rows * (DEFAULT_APP_ROW_H + DEFAULT_APP_ROW_GAP) - default_app_panel_height(0);
    (free / DEFAULT_APP_CHOICE_H).max(1) as usize
}

/// Single types per page of the sub page: two columns of rows above the
/// navigation.
pub(crate) fn default_apps_type_slots(content_h: u32) -> usize {
    let body = settings_group_body_height(content_h) as i32;
    let free = body - niwoe_tokens::Controls::MIN_HEIGHT;
    let rows = (free / (DEFAULT_APP_ROW_H + DEFAULT_APP_ROW_GAP)).max(1);
    rows as usize * 2
}

fn default_apps_link(id: &'static str, label: &'static str, enabled: bool) -> niwoe_ui::widget::collection::ActionButton {
    let mut link = niwoe_ui::widget::collection::ActionButton::link(enabled.then_some(id), label);
    // As high as the heading's caps line, so both share one line.
    link.height = niwoe_tokens::Store::DEFAULT.label_height;
    link
}

fn build_default_apps_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    let page = ctx.default_apps;
    let row_w = settings_group_inner_width(ctx.content_w);
    let description: std::borrow::Cow<'static, str> = if page.status.message.is_empty() {
        niwoe_i18n::tr(DEFAULT_APPS_DESCRIPTION).into()
    } else {
        page.status.message.clone().into()
    };
    let ready = page.snapshot.is_some() && !page.status.busy;
    let Some(snapshot) = page.snapshot.as_ref() else {
        let body = settings_text_row(
            t!("Reading apps"),
            t!("Checking installed apps and saved associations."),
            row_w,
            None,
            false,
            None,
            None,
            ctx.pal,
        );
        return build_settings_group_page(ctx.content_w, ctx.content_h, t!("Which app opens what"), description, body);
    };
    if page.types {
        return build_settings_group_page_with_links(
            ctx.content_w,
            ctx.content_h,
            (t!("All file types"), if page.status.message.is_empty() {
                t!("A choice here applies to this one file type only.").into()
            } else {
                description
            }),
            vec![default_apps_link("default-apps-back", t!("‹ Back to the groups"), true)],
            default_apps_types_body(ctx, snapshot, row_w),
        );
    }
    build_settings_group_page_with_links(
        ctx.content_w,
        ctx.content_h,
        (t!("Which app opens what"), description),
        vec![
            default_apps_link("default-apps-types", t!("All file types ›"), ready),
            default_apps_link("default-apps-reset", t!("Reset to defaults"), ready),
        ],
        default_apps_overview(ctx, snapshot, row_w),
    )
}

/// The categories in pairs; the open one on its own panel below its pair.
fn default_apps_overview(
    ctx: &SettingsContentContext<'_>,
    snapshot: &crate::default_apps::Snapshot,
    row_w: i32,
) -> Box<dyn Widget> {
    use crate::default_apps::{DefaultAppCategory, Subject};
    let cell = (row_w - DEFAULT_APP_COLUMN_GAP) / 2;
    let fold = default_app_fold(cell, DefaultAppCategory::ALL.iter().map(|c| c.label()));
    let mut rows: Vec<Box<dyn Widget>> = Vec::new();
    let mut pending: Option<Box<dyn Widget>> = None;
    let mut deferred: Option<Box<dyn Widget>> = None;
    for (index, &category) in DefaultAppCategory::ALL.iter().enumerate() {
        let Some(assignment) = snapshot.groups.get(index) else {
            continue;
        };
        let open = ctx.default_apps.open == Some(Subject::Group(category))
            && assignment.current().is_some();
        let subject = Subject::Group(category);
        if open {
            let header = default_app_group_row(ctx, index, assignment, (row_w, false), true);
            let panel = default_app_panel(ctx, subject, header, assignment, row_w);
            if pending.is_some() {
                deferred = Some(panel);
            } else {
                rows.push(panel);
            }
            continue;
        }
        let row = Box::new(default_app_group_row(ctx, index, assignment, (cell, fold), false)) as Box<dyn Widget>;
        match pending.take() {
            Some(first) => {
                rows.push(Box::new(Container::row(DEFAULT_APP_COLUMN_GAP, vec![first, row])));
                rows.extend(deferred.take());
            }
            None => pending = Some(row),
        }
    }
    if let Some(first) = pending {
        rows.push(Box::new(Container::row(DEFAULT_APP_COLUMN_GAP, vec![first])));
    }
    rows.extend(deferred);
    Box::new(Container::column(DEFAULT_APP_ROW_GAP, rows))
}

/// A category's row: its program and origin, or "fehlt" with the store.
fn default_app_group_row(
    ctx: &SettingsContentContext<'_>,
    index: usize,
    assignment: &crate::default_apps::Assignment,
    (width, fold): (i32, bool),
    open: bool,
) -> DefaultAppRow {
    let category = crate::default_apps::DefaultAppCategory::ALL[index];
    let pal = ctx.pal;
    let mark = DefaultAppMark::symbol(category.symbol(), pal.accent);
    let side = niwoe_tokens::Controls::SYMBOL_SIZE;
    match (assignment.current(), assignment.origin) {
        (Some(program), Some(origin)) => {
            let chevron = if open {
                niwoe_ui::effect::Symbol::ChevronUp
            } else {
                niwoe_ui::effect::Symbol::ChevronDown
            };
            DefaultAppRow::new(
                default_apps_group_id(index),
                width,
                !open,
                mark,
                category.label(),
                &program.name,
                (
                    DefaultAppTrailing::Origin {
                        label: origin.label(),
                        chevron: niwoe_ui::effect::symbol_icon(chevron, pal.text_dim, side),
                    },
                    fold,
                ),
                None,
            )
        }
        _ => {
            let mut pill = niwoe_ui::widget::collection::ActionButton::new(
                (!ctx.default_apps.status.busy).then(|| default_apps_store_id(index)).flatten(),
                t!("Store"),
                false,
            );
            pill.symbol = niwoe_ui::effect::symbol_icon(niwoe_ui::effect::Symbol::Store, pal.text, side);
            DefaultAppRow::new(
                None,
                width,
                true,
                mark,
                category.label(),
                t!("No app installed"),
                (
                    DefaultAppTrailing::Missing(niwoe_ui::effect::symbol_icon(
                        niwoe_ui::effect::Symbol::Warning,
                        pal.warning,
                        side,
                    )),
                    fold,
                ),
                Some(pill),
            )
        }
    }
}

/// A single type's row on the sub page.
fn default_app_type_row(
    ctx: &SettingsContentContext<'_>,
    index: usize,
    entry: &crate::default_apps::TypeEntry,
    (width, fold): (i32, bool),
    open: bool,
) -> DefaultAppRow {
    let pal = ctx.pal;
    let side = niwoe_tokens::Controls::SYMBOL_SIZE;
    let mark = DefaultAppMark::symbol(entry.category.symbol(), pal.accent);
    let a = &entry.assignment;
    // The type itself, unless it is the title already.
    let with_type = |text: &str| {
        if entry.label == entry.mime {
            text.to_owned()
        } else {
            format!("{text} · {}", entry.mime)
        }
    };
    let (subtitle, trailing) = match (a.current(), a.origin) {
        (Some(program), Some(origin)) => (
            with_type(&program.name),
            DefaultAppTrailing::Origin {
                label: origin.label(),
                chevron: niwoe_ui::effect::symbol_icon(
                    if open {
                        niwoe_ui::effect::Symbol::ChevronUp
                    } else {
                        niwoe_ui::effect::Symbol::ChevronDown
                    },
                    pal.text_dim,
                    side,
                ),
            },
        ),
        _ => (
            with_type(t!("No app")),
            DefaultAppTrailing::Missing(niwoe_ui::effect::symbol_icon(
                niwoe_ui::effect::Symbol::Warning,
                pal.warning,
                side,
            )),
        ),
    };
    DefaultAppRow::new(
        default_apps_type_id(index),
        width,
        !open,
        mark,
        &entry.label,
        &subtitle,
        (trailing, fold),
        None,
    )
}

/// The open category or type: its row, its programs (paged), the store
/// link and the note.
fn default_app_panel(
    ctx: &SettingsContentContext<'_>,
    subject: crate::default_apps::Subject,
    header: DefaultAppRow,
    assignment: &crate::default_apps::Assignment,
    row_w: i32,
) -> Box<dyn Widget> {
    let page = ctx.default_apps;
    let pal = ctx.pal;
    let s = niwoe_tokens::Spacing::DEFAULT;
    let slots = default_apps_choice_slots(ctx.content_h, page.types);
    let count = assignment.programs.len();
    let pages = count.div_ceil(slots).max(1);
    let shown_page = page.choice_page.min(pages - 1);
    let range = provider_page_range(shown_page, slots, count);
    let choice_w = row_w - DEFAULT_APP_INDENT - DEFAULT_APP_PAD;
    let current = assignment.current().map(|p| p.id.as_str());
    let mark_side = niwoe_tokens::Hub::DEFAULT.icon_box_size - s.xs;
    let symbol = niwoe_tokens::Controls::SYMBOL_SIZE as i32;
    let room = choice_w - s.md * 2 - mark_side - symbol - s.md - s.lg;
    let body = Typography::DEFAULT.body_size as f32;
    let caption = Typography::DEFAULT.caption_size as f32;
    let snapshot = page.snapshot.as_ref();
    let mut children: Vec<Box<dyn Widget>> = vec![Box::new(header)];
    for (i, program) in assignment.programs.iter().enumerate().take(range.end).skip(range.start) {
        let check = (current == Some(program.id.as_str()))
            .then(|| niwoe_ui::effect::symbol_icon(niwoe_ui::effect::Symbol::Check, pal.accent, symbol as u32))
            .flatten();
        children.push(Box::new(DefaultAppChoice {
            id: (!page.status.busy).then(|| default_apps_choice_id(i)).flatten(),
            width: choice_w,
            mark: DefaultAppMark::program(snapshot.and_then(|s| s.icon(program)), &program.name),
            title: niwoe_ui::truncate_to_fit(&program.name, room, body).into(),
            subtitle: niwoe_ui::truncate_to_fit(&assignment.detail_of(program), room, caption).into(),
            check,
        }));
    }
    let category = subject.category().unwrap_or(crate::default_apps::DefaultAppCategory::ALL[0]);
    let category_index = crate::default_apps::DefaultAppCategory::ALL
        .iter()
        .position(|c| *c == category)
        .unwrap_or(0);
    let mut link = niwoe_ui::widget::collection::ActionButton::link(
        default_apps_store_id(category_index),
        category.store_link(),
    );
    link.height = DEFAULT_APP_FOOTER_H;
    let mut footer: Vec<Box<dyn Widget>> = Vec::new();
    let mut rest = choice_w - link.width();
    footer.push(Box::new(link));
    let note = if pages > 1 {
        let mut pager: Vec<niwoe_ui::widget::collection::ActionButton> = Vec::new();
        for (id, label, enabled) in [
            ("default-apps-choices-previous", t!("‹ Previous"), shown_page > 0),
            ("default-apps-choices-next", t!("Next ›"), shown_page + 1 < pages),
        ] {
            let mut button = niwoe_ui::widget::collection::ActionButton::link(enabled.then_some(id), label);
            button.height = DEFAULT_APP_FOOTER_H;
            rest -= button.width();
            pager.push(button);
        }
        let note = DefaultAppNote {
            width: rest - s.md,
            text: t!("{page} of {pages}", page = shown_page + 1, pages = pages).into(),
        };
        footer.push(Box::new(note));
        footer.extend(pager.into_iter().map(|b| Box::new(b) as Box<dyn Widget>));
        None
    } else {
        Some(DefaultAppNote {
            width: rest,
            text: niwoe_i18n::tr(DEFAULT_APP_NOTE).into(),
        })
    };
    footer.extend(note.map(|n| Box::new(n) as Box<dyn Widget>));
    let mut footer_style = WidgetStyle {
        flex_direction: FlexDirection::Row,
        gap: UiSize {
            width: ui_length(0.0_f32),
            height: ui_length(0.0_f32),
        },
        ..Default::default()
    };
    footer_style.margin.left = ui_length(DEFAULT_APP_INDENT as f32);
    children.push(Box::new(Container::new(footer_style, footer)));
    Box::new(DefaultAppPanel {
        width: row_w,
        height: default_app_panel_height(range.len()),
        children,
    })
}

/// The sub page: the single types in pairs and the navigation, or the
/// open type alone.
fn default_apps_types_body(
    ctx: &SettingsContentContext<'_>,
    snapshot: &crate::default_apps::Snapshot,
    row_w: i32,
) -> Box<dyn Widget> {
    let page = ctx.default_apps;
    let count = snapshot.types.len().min(DEFAULT_APP_TYPE_MAX);
    if let Some(crate::default_apps::Subject::Type(index)) = page.open {
        if let Some(entry) = snapshot.types.get(index).filter(|_| index < count) {
            let header = default_app_type_row(ctx, index, entry, (row_w, false), true);
            return default_app_panel(
                ctx,
                crate::default_apps::Subject::Type(index),
                header,
                &entry.assignment,
                row_w,
            );
        }
    }
    let slots = default_apps_type_slots(ctx.content_h);
    let pages = count.div_ceil(slots).max(1);
    let shown = page.page.min(pages - 1);
    let range = provider_page_range(shown, slots, count);
    let cell = (row_w - DEFAULT_APP_COLUMN_GAP) / 2;
    let fold = default_app_fold(cell, snapshot.types[range.clone()].iter().map(|t| t.label.as_str()));
    let mut rows: Vec<Box<dyn Widget>> = Vec::new();
    let mut pending: Option<Box<dyn Widget>> = None;
    for index in range {
        let row = Box::new(default_app_type_row(ctx, index, &snapshot.types[index], (cell, fold), false)) as Box<dyn Widget>;
        match pending.take() {
            Some(first) => rows.push(Box::new(Container::row(DEFAULT_APP_COLUMN_GAP, vec![first, row]))),
            None => pending = Some(row),
        }
    }
    if let Some(first) = pending {
        rows.push(Box::new(Container::row(DEFAULT_APP_COLUMN_GAP, vec![first])));
    }
    let list = Box::new(Container::column(DEFAULT_APP_ROW_GAP, rows)) as Box<dyn Widget>;
    let navigation = default_apps_navigation(row_w, shown, pages, t!("{count} file types", count = count));
    Box::new(Container::column(DEFAULT_APP_ROW_GAP, vec![list, navigation]))
}
