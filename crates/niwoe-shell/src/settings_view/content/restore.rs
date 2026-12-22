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
    "Programme und Systemeinstellungen sind danach wieder wie zu diesem Zeitpunkt.",
    "Deine Dateien und deine persönlichen Einstellungen bleiben, wie sie jetzt sind.",
    "Was seitdem installiert oder aktualisiert wurde, muss danach neu installiert werden.",
    "Der heutige Stand wird beiseitegelegt und nach 14 Tagen beim nächsten Update gelöscht. \
     Wirksam wird alles mit einem Neustart.",
];

fn build_restore_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    let armed = ctx.armed_power.is_some_and(|(id, elapsed)| {
        id == "power-restart" && elapsed * 1000.0 < crate::POWER_ARM_TIMEOUT_MS as f32
    });
    restore_page(ctx.content_w, ctx.content_h, ctx.updates, armed, ctx.pal)
}

fn restore_page(
    content_w: u32,
    content_h: u32,
    view: &crate::updates::View,
    armed: bool,
    pal: &niwoe_ui::style::Palette,
) -> Box<dyn Widget> {
    let w = settings_group_inner_width(content_w);
    let rows = match (&view.running, &view.restore.chosen) {
        (None, Some(chosen)) if !view.restore.aside => restore_question(chosen, w, pal),
        _ => restore_list(content_h, view, armed, w, pal),
    };
    build_settings_group_page(
        content_w,
        content_h,
        "Snapshots des Systems",
        "NIWOE legt vor jeder Änderung an den Programmen einen an und behält die letzten fünf.",
        Box::new(Container::column(SETTINGS_CHROME.option_gap, rows)),
    )
}

fn restore_row(
    symbol: niwoe_ui::effect::Symbol,
    color: Color,
    (title, line): (&str, &str),
    trailing: niwoe_ui::widget::collection::Trailing,
    width: i32,
) -> Box<dyn Widget> {
    use niwoe_ui::widget::collection::{ItemRow, Mark};
    let side = niwoe_tokens::Spacing::DEFAULT.xl as u32;
    let mark = niwoe_ui::effect::symbol_icon(symbol, color, side)
        .map_or_else(|| Mark::letter(title), Mark::Image);
    Box::new(ItemRow::new(
        None,
        width,
        mark,
        (title, None, line),
        trailing,
    ))
}

fn restore_question(
    chosen: &crate::updates::restore::Snapshot,
    w: i32,
    pal: &niwoe_ui::style::Palette,
) -> Vec<Box<dyn Widget>> {
    use niwoe_ui::widget::collection::{wrap_paragraphs, ActionButton, TextBlock, Trailing};
    let lines = wrap_paragraphs(RESTORE_QUESTION.map(|text| (true, text)), w);
    vec![
        restore_row(
            niwoe_ui::effect::Symbol::History,
            pal.accent,
            (
                &format!("Zum Stand vom {} zurückkehren?", chosen.time),
                chosen.reason(),
            ),
            Trailing::None,
            w,
        ),
        Box::new(TextBlock::new(lines.into(), w, i32::MAX)),
        Box::new(Container::row(
            niwoe_tokens::Spacing::DEFAULT.sm,
            vec![
                Box::new(ActionButton::new(Some("restore-go"), "Zurückkehren", true)),
                Box::new(ActionButton::new(Some("restore-no"), "Abbrechen", false)),
            ],
        )),
    ]
}

fn restore_list(
    content_h: u32,
    view: &crate::updates::View,
    armed: bool,
    w: i32,
    pal: &niwoe_ui::style::Palette,
) -> Vec<Box<dyn Widget>> {
    use crate::updates::{text, Job};
    use niwoe_ui::effect::Symbol;
    use niwoe_ui::widget::collection::{ActionButton, Trailing};
    let restore = &view.restore;
    let mut rows = Vec::new();
    if let Some(running) = &view.running {
        let line = if matches!(running.job, Job::Rollback(_)) {
            text::phase_label(&running.phase)
        } else {
            "Zurückkehren geht wieder, wenn der Vorgang fertig ist."
        };
        let title = if matches!(running.job, Job::Rollback(_)) {
            "Snapshot wird wiederhergestellt"
        } else {
            "Die Paketverwaltung arbeitet gerade"
        };
        rows.push(restore_row(
            Symbol::Refresh,
            pal.accent,
            (title, line),
            Trailing::None,
            w,
        ));
    } else if restore.aside {
        // Two choices, like every other restart of the shell.
        let label = if armed {
            "Wirklich neu starten"
        } else {
            "Neu starten"
        };
        rows.push(restore_row(
            Symbol::CheckCircle,
            pal.success,
            (
                "Der Snapshot ist wiederhergestellt",
                "Er gilt ab dem nächsten Start. Bis dahin lässt sich nichts installieren.",
            ),
            Trailing::Action(ActionButton::new(Some("power-restart"), label, true)),
            w,
        ));
    } else if let Some(done) = view
        .finished
        .as_ref()
        .filter(|f| !f.success && matches!(f.job, Job::Rollback(_)))
    {
        let title = text::error_message(&done.code);
        let line = done.detail.trim_start_matches("niwoe-rollback: ");
        rows.push(restore_row(
            Symbol::Warning,
            pal.warning,
            (title, line),
            Trailing::None,
            w,
        ));
    }
    let empty = match &restore.read {
        Err(code) => Some(("Snapshots nicht lesbar", text::error_message(code))),
        Ok(false) => Some(("Snapshots werden gelesen", "Der Paketdienst wird gefragt.")),
        Ok(true) if restore.list.is_empty() => Some((
            "Noch kein Snapshot",
            "Der erste entsteht mit dem nächsten Update oder dem nächsten Programm.",
        )),
        Ok(true) => None,
    };
    if let Some(texts) = empty {
        rows.push(restore_row(
            Symbol::History,
            pal.text_dim,
            texts,
            Trailing::None,
            w,
        ));
        return rows;
    }
    let free = view.running.is_none() && !restore.aside;
    let row_h = niwoe_tokens::Store::DEFAULT.row_height;
    let gap = SETTINGS_CHROME.option_gap;
    // The line about the boot menu gives way to news above the list: all
    // five snapshots stay reachable on the minimum canvas.
    let note = rows.is_empty();
    let used = if note { row_h / 2 + gap } else { row_h + gap };
    let fit = settings_group_rows(content_h, used, row_h);
    for (snapshot, id) in restore.list.iter().zip(RESTORE_IDS).take(fit) {
        let trailing = if free {
            Trailing::Action(ActionButton::new(Some(id), "Zurückkehren", false))
        } else {
            Trailing::None
        };
        rows.push(restore_row(
            Symbol::History,
            pal.text_dim,
            (&snapshot.time, snapshot.reason()),
            trailing,
            w,
        ));
    }
    if note {
        rows.push(Box::new(niwoe_ui::widget::collection::TextLine::new(
            "Startet das System einmal nicht, hilft im Startmenü „Einen Snapshot wiederherstellen“.",
            w,
            true,
            true,
        )));
    }
    rows
}
