/// The page "Aktualisierungen" of the store, in a page column
/// `content_w` × `content_h` (below the head).
pub(crate) fn build_updates_page(
    content_w: u32,
    content_h: u32,
    view: &crate::updates::View,
    pal: &niwoe_ui::style::Palette,
) -> Box<dyn Widget> {
    struct Ctx<'a> {
        content_w: u32,
        content_h: u32,
        updates: &'a crate::updates::View,
        pal: &'a niwoe_ui::style::Palette,
    }
    let ctx = &Ctx {
        content_w,
        content_h,
        updates: view,
        pal,
    };
    use crate::updates::{text, CheckState, Service};
    let c = SETTINGS_CHROME;
    let row_w = settings_group_inner_width(ctx.content_w);
    let pair_h = niwoe_tokens::Controls::TEXT_PAIR_HEIGHT;
    let button_h = niwoe_tokens::Controls::MIN_HEIGHT;
    let view = ctx.updates;
    let mut rows: Vec<Box<dyn Widget>> = Vec::new();
    let mut used = 0;
    let add = |rows: &mut Vec<Box<dyn Widget>>, used: &mut i32, row: Box<dyn Widget>, h: i32| {
        rows.push(row);
        *used += h + c.option_gap;
    };

    // Head: how many, when checked, and the two actions.
    let (title, subtitle): (String, String) = match &view.check {
        CheckState::Idle | CheckState::Checking => (
            "Wird geprüft …".into(),
            "Die Paketquellen werden abgefragt.".into(),
        ),
        CheckState::Failed(code) => (
            "Prüfen fehlgeschlagen".into(),
            text::error_message(code).into(),
        ),
        CheckState::Ready => (
            text::count(view.entries.len()),
            view.checked_at
                .as_deref()
                .map(|t| format!("Zuletzt geprüft: {t}"))
                .unwrap_or_default(),
        ),
    };
    let button_w = c.wallpaper_control_width;
    let primary_w = button_w + c.option_gap * 4;
    let mut head: Vec<Box<dyn Widget>> = vec![settings_text_row(
        title,
        subtitle,
        row_w - button_w - primary_w - c.option_gap * 2,
        None,
        false,
        Some(niwoe_ui::effect::Symbol::Download),
        None,
        ctx.pal,
    )];
    if let Some(running) = &view.running {
        head.push(Box::new(SettingsControl {
            id: Some("updates-cancel"),
            label: if running.cancel_requested {
                "Wird abgebrochen …".into()
            } else {
                "Abbrechen".into()
            },
            width: button_w + primary_w + c.option_gap,
            disabled: !running.cancellable,
            selected: false,
            kind: niwoe_ui::widget::ComponentKind::Button,
        }));
    } else {
        head.push(Box::new(SettingsControl {
            id: Some("updates-check"),
            label: "Jetzt prüfen".into(),
            width: button_w,
            disabled: view.check == CheckState::Checking,
            selected: false,
            kind: niwoe_ui::widget::ComponentKind::Button,
        }));
        if view.can_install() {
            head.push(Box::new(UpdatePrimaryButton {
                id: "updates-install",
                label: "Alle aktualisieren",
                width: primary_w,
            }));
        } else if view.install_waits() {
            head.push(Box::new(SettingsControl {
                id: None,
                label: "Alle aktualisieren".into(),
                width: primary_w,
                disabled: true,
                selected: false,
                kind: niwoe_ui::widget::ComponentKind::Button,
            }));
        }
    }
    let head = Container::new(
        WidgetStyle {
            flex_direction: FlexDirection::Row,
            align_items: Some(niwoe_ui::AlignItems::Center),
            gap: UiSize {
                width: ui_length(c.option_gap as f32),
                height: ui_length(0.0_f32),
            },
            ..Default::default()
        },
        head,
    );
    add(&mut rows, &mut used, Box::new(head), pair_h);

    // Snapshot before the update, or why there is none.
    let (notice_title, notice) = match view.service {
        Service::Missing => (
            "Nur Anzeige",
            "Der Paketdienst ist nicht installiert; Aktualisierungen lassen sich hier nicht \
             installieren."
                .to_string(),
        ),
        _ => (
            "Snapshot",
            text::snapshot_notice(view.snapshots.as_ref()),
        ),
    };
    add(
        &mut rows,
        &mut used,
        settings_text_row(
            notice_title,
            notice,
            row_w,
            None,
            false,
            Some(niwoe_ui::effect::Symbol::Lock),
            None,
            ctx.pal,
        ),
        pair_h,
    );

    // While it runs: phase, package, bar.
    if let Some(running) = &view.running {
        let percent = (running.fraction * 100.0).round() as u32;
        let detail = if running.item.is_empty() {
            format!("{percent} %")
        } else {
            format!("{} · {percent} %", running.item)
        };
        add(
            &mut rows,
            &mut used,
            settings_text_row(
                text::phase_label(&running.phase),
                detail,
                row_w,
                None,
                true,
                Some(niwoe_ui::effect::Symbol::Refresh),
                None,
                ctx.pal,
            ),
            pair_h,
        );
        add(
            &mut rows,
            &mut used,
            Box::new(UpdateProgressBar {
                fraction: running.fraction as f32,
                width: row_w,
            }),
            niwoe_tokens::Controls::TRACK_HEIGHT,
        );
    } else if let Some(done) = view.update_result() {
        // The result: what happened, the snapshot, what is needed now.
        let mut detail = if done.success {
            text::snapshot_line(&done.snapshot, view.snapshots.as_ref())
        } else {
            text::error_message(&done.code).to_string()
        };
        // A restart gets its own row below; logging out only this hint.
        if done.effect == "relogin" {
            detail = format!("Abmelden nötig · {detail}");
        }
        add(
            &mut rows,
            &mut used,
            settings_text_row(
                text::finished_title(done.success, &done.code, done.changed.len()),
                detail,
                row_w,
                None,
                false,
                Some(if done.success {
                    niwoe_ui::effect::Symbol::Check
                } else {
                    niwoe_ui::effect::Symbol::Warning
                }),
                None,
                ctx.pal,
            ),
            pair_h,
        );
        if done.effect == "restart" {
            add(
                &mut rows,
                &mut used,
                settings_text_row(
                    "Neustart nötig",
                    "Die Kachel „Neu starten“ im Statusmenü ist markiert, bis neu gestartet \
                     wurde.",
                    row_w,
                    None,
                    false,
                    Some(niwoe_ui::effect::Symbol::Power),
                    None,
                    ctx.pal,
                ),
                pair_h,
            );
        }
    }

    // The log on request, otherwise the packages.
    if !view.log.is_empty() {
        add(
            &mut rows,
            &mut used,
            Box::new(SettingsControl {
                id: Some("updates-log"),
                label: if view.log_open {
                    "Protokoll ausblenden".into()
                } else {
                    "Protokoll anzeigen".into()
                },
                width: row_w,
                disabled: false,
                selected: view.log_open,
                kind: niwoe_ui::widget::ComponentKind::Button,
            }),
            button_h,
        );
    }
    let free = settings_group_body_height(ctx.content_h) as i32 - used;
    if view.log_open && !view.log.is_empty() {
        rows.push(Box::new(UpdateLogLines::new(view.log.iter(), row_w, free)));
    } else if view.running.is_none() && !view.entries.is_empty() {
        let slots = settings_group_rows(ctx.content_h, used, pair_h) * 2;
        let half_w = (row_w - c.option_gap) / 2;
        let shown = if view.entries.len() > slots {
            slots.saturating_sub(1)
        } else {
            slots
        };
        let mut cells: Vec<Box<dyn Widget>> = view
            .entries
            .iter()
            .take(shown)
            .map(|e| {
                let mut subtitle = text::versions(&e.current, &e.new, e.download);
                if let Some(effect) = text::effect_label(&e.effect) {
                    subtitle = format!("{effect} · {subtitle}");
                }
                let mut row = niwoe_ui::widget::TextRow::new(e.name.clone(), subtitle, half_w);
                row.trailing = text::effect_label(&e.effect).and_then(|_| {
                    niwoe_ui::effect::symbol_icon(
                        niwoe_ui::effect::Symbol::Warning,
                        ctx.pal.warning,
                        niwoe_tokens::Controls::SYMBOL_SIZE,
                    )
                });
                Box::new(row) as Box<dyn Widget>
            })
            .collect();
        if view.entries.len() > shown {
            cells.push(settings_text_row(
                "…",
                format!("+{} weitere", view.entries.len() - shown),
                half_w,
                None,
                false,
                None,
                None,
                ctx.pal,
            ));
        }
        let mut cells = cells.into_iter();
        loop {
            let pair: Vec<_> = cells.by_ref().take(2).collect();
            if pair.is_empty() {
                break;
            }
            rows.push(Box::new(Container::row(c.option_gap, pair)));
        }
    }

    build_settings_group_page(
        ctx.content_w,
        ctx.content_h,
        "Systemaktualisierungen",
        "Aktualisierungen aus den Void-Paketquellen, installiert über den Paketdienst.",
        Box::new(Container::column(c.option_gap, rows)),
    )
}
