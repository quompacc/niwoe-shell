/// Ids of the rows' buttons; the service keeps five snapshots, some may be
/// there from before. Matched by the `restore-ask-` prefix.
pub(crate) const RESTORE_IDS: &[&str] = &[
    "restore-ask-0",
    "restore-ask-1",
    "restore-ask-2",
    "restore-ask-3",
    "restore-ask-4",
    "restore-ask-5",
    "restore-ask-6",
    "restore-ask-7",
];

/// What a return changes, asked before it runs.
const RESTORE_QUESTION: [&str; 4] = [
    mark!("Apps and system settings go back to how they were at that time."),
    mark!("Your files and personal settings stay as they are now."),
    mark!("Anything installed or updated since then has to be installed again."),
    niwoe_i18n::mark!("Today's state is set aside and deleted with the next update after 14 days. Everything takes effect with a restart."),
];

fn build_restore_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    let armed = ctx.armed_power.is_some_and(|(id, elapsed)| {
        id == "power-restart" && elapsed * 1000.0 < crate::POWER_ARM_TIMEOUT_MS as f32
    });
    let size = (ctx.content_w, ctx.content_h);
    restore_page(size, ctx.form, ctx.updates, armed, ctx.pal)
}

fn restore_page(
    size: (u32, u32),
    form: FormView,
    view: &crate::updates::View,
    armed: bool,
    pal: &niwoe_ui::style::Palette,
) -> Box<dyn Widget> {
    let width = settings_group_width(size.0);
    let cards = match (&view.running, &view.restore.chosen) {
        (None, Some(chosen)) if !view.restore.aside => vec![restore_question(chosen, width, pal)],
        _ => restore_list(view, armed, width, pal),
    };
    form_page(size, form, cards)
}

fn restore_row(
    symbol: niwoe_ui::effect::Symbol,
    color: Color,
    (title, note): (&str, &str),
    control: Option<Box<dyn Widget>>,
) -> FormRow {
    let side = niwoe_tokens::Controls::SYMBOL_SIZE;
    FormRow::new(title, note.to_string(), control)
        .with_icon(niwoe_ui::effect::symbol_icon(symbol, color, side))
}

fn restore_question(
    chosen: &crate::updates::restore::Snapshot,
    width: i32,
    pal: &niwoe_ui::style::Palette,
) -> FormCard {
    use niwoe_ui::widget::collection::{wrap_paragraphs, TextBlock};
    let row = restore_row(
        niwoe_ui::effect::Symbol::History,
        pal.accent,
        (
            &t!("Go back to the state of {time}?", time = chosen.time),
            chosen.reason(),
        ),
        Some(two_buttons([
            ("restore-no", t!("Cancel"), false),
            ("restore-go", t!("Go back"), true),
        ])),
    );
    let pad = niwoe_tokens::Form::DEFAULT.row_pad;
    let inner = width - pad * 2;
    let lines = wrap_paragraphs(
        RESTORE_QUESTION.map(|text| (true, niwoe_i18n::tr(text))),
        inner,
    );
    let block = TextBlock::new(lines.into(), inner, i32::MAX);
    let height = block.style().size.height.into_option().unwrap_or(0.0) as i32 + pad * 2;
    let text = Container::new(
        WidgetStyle {
            size: UiSize {
                width: ui_length(width as f32),
                height: ui_length(height as f32),
            },
            padding: TaffyRect {
                left: ui_length(pad as f32),
                right: ui_length(pad as f32),
                top: ui_length(pad as f32),
                bottom: ui_length(pad as f32),
            },
            ..Default::default()
        },
        vec![Box::new(block)],
    );
    FormCard::new("", [row], width).below(Box::new(text), height)
}

fn restore_list(
    view: &crate::updates::View,
    armed: bool,
    width: i32,
    pal: &niwoe_ui::style::Palette,
) -> Vec<FormCard> {
    use crate::updates::{text, Job};
    use niwoe_ui::effect::Symbol;
    let restore = &view.restore;
    let button = |id, label: &'static str, primary| {
        Some(Box::new(FormButton {
            id: Some(id),
            label: label.into(),
            primary,
        }) as Box<dyn Widget>)
    };
    let mut cards = Vec::new();
    let news = if let Some(running) = &view.running {
        let texts = if matches!(running.job, Job::Rollback(_)) {
            (
                t!("Restoring the snapshot"),
                text::phase_label(&running.phase),
            )
        } else {
            (
                t!("The package manager is busy"),
                t!("You can go back again once the task is finished."),
            )
        };
        Some(restore_row(Symbol::Refresh, pal.accent, texts, None))
    } else if restore.aside {
        // Two clicks, like every other restart of the shell.
        let label = if armed {
            t!("Really restart")
        } else {
            t!("Restart")
        };
        Some(restore_row(
            Symbol::CheckCircle,
            pal.success,
            (
                t!("The snapshot is restored"),
                t!("It takes effect at the next start. Until then nothing can be installed."),
            ),
            button("power-restart", label, true),
        ))
    } else {
        view.finished
            .as_ref()
            .filter(|f| !f.success && matches!(f.job, Job::Rollback(_)))
            .map(|done| {
                let title = text::error_message(&done.code);
                let line = done.detail.trim_start_matches("niwoe-rollback: ");
                restore_row(Symbol::Warning, pal.warning, (title, line), None)
            })
    };
    cards.extend(news.map(|row| FormCard::new("", [row], width)));
    let empty = match &restore.read {
        Err(code) => Some((t!("Snapshots cannot be read"), text::error_message(code))),
        Ok(false) => Some((t!("Reading snapshots"), "")),
        Ok(true) if restore.list.is_empty() => Some((
            t!("No snapshot yet"),
            t!("The first one is taken with the next update or the next app."),
        )),
        Ok(true) => None,
    };
    if let Some(texts) = empty {
        let row = restore_row(Symbol::History, pal.text_dim, texts, None);
        cards.push(FormCard::new("", [row], width));
        return cards;
    }
    let free = view.running.is_none() && !restore.aside;
    let rows = restore.list.iter().zip(RESTORE_IDS).map(|(snapshot, id)| {
        restore_row(
            Symbol::History,
            pal.text_dim,
            (&snapshot.time, snapshot.reason()),
            button(*id, t!("Go back …"), false).filter(|_| free),
        )
    });
    cards.push(FormCard::new(
        t!("Taken before every change to the apps, the last five are kept"),
        rows,
        width,
    ));
    cards.push(FormCard::new(
        "",
        [FormRow::new(
            t!("If the system does not start"),
            t!("Choose “Einen Snapshot wiederherstellen” (restore a snapshot) in the boot menu."),
            None,
        )],
        width,
    ));
    cards
}
