//! The store's page "Aktualisierungen" (draft panel "Updates"): the count
//! and when it was checked with t!("Check now") and t!("Update all"),
//! the snapshot notice, then what runs (t!("Updating") with its bar,
//! or the store's own job), what waits, the result, and at the foot the
//! restart note and the log.
//!
//! The service reports one fraction for the whole run and the package it
//! works on; so the running row shows that package with the run's
//! progress, the others wait.
use super::updates_parts::{tone_color, HeadTitle, LogLines, Notice};
use super::{mark, rows_fitting, spacer, symbol, Inner, StoreState, S};
use crate::updates::{text, CheckState, Entry, Job, Service, View};
use niwoe_i18n::t;
use niwoe_tokens::Spacing;
use niwoe_ui::effect::Symbol;
use niwoe_ui::widget::collection::{
    ActionButton, ItemRow, Mark, SectionLabel, Status, TextLine, Tone, Trailing,
};
use niwoe_ui::{
    ui_length, widget::Container, widget::Widget, AlignItems, FlexDirection, Theme, UiSize,
    WidgetStyle,
};

pub(super) fn build(inner: Inner, state: &StoreState<'_>, theme: &Theme) -> Vec<Box<dyn Widget>> {
    let view = state.updates;
    let w = inner.width;
    let mut out: Vec<Box<dyn Widget>> = Vec::new();
    let mut used = 0;

    // The head: count and time, the actions.
    let mut actions = head_actions(view);
    for action in &mut actions {
        action.height = S.main_action_height;
    }
    let actions_w: i32 = actions.iter().map(ActionButton::width).sum::<i32>()
        + Spacing::DEFAULT.sm * actions.len().saturating_sub(1) as i32;
    let (title, line) = head_text(view);
    let head = vec![
        Box::new(HeadTitle::new(&title, &line, w - actions_w - S.item_gap)) as Box<dyn Widget>,
        Box::new(Container::row(
            Spacing::DEFAULT.sm,
            actions
                .into_iter()
                .map(|a| Box::new(a) as Box<dyn Widget>)
                .collect(),
        )),
    ];
    out.push(Box::new(Container::new(
        WidgetStyle {
            flex_direction: FlexDirection::Row,
            align_items: Some(AlignItems::Center),
            gap: UiSize {
                width: ui_length(S.item_gap as f32),
                height: ui_length(0.0_f32),
            },
            ..Default::default()
        },
        head,
    )));
    used += S.main_action_height;

    // The snapshot before the update, or why nothing can be installed.
    let notice = match view.service {
        Service::Missing => {
            t!("View only: the package service is not installed, so nothing can be installed here.")
                .to_string()
        }
        _ => text::snapshot_notice(view.snapshots.as_ref()),
    };
    let notice = Notice::new(
        symbol(Symbol::Shield, theme.palette.text_dim),
        &notice,
        "",
        w,
    );
    out.push(spacer(S.item_gap));
    used += S.item_gap + niwoe_tokens::Controls::FORM_HEIGHT;
    out.push(Box::new(notice));

    // The foot: the restart note and the log's link, at the bottom.
    let restart = view.entries.iter().any(|e| e.effect == "restart");
    let log_link = (!view.log.is_empty()).then(|| {
        let label = if view.log_open {
            t!("Hide log ›")
        } else {
            t!("Show log ›")
        };
        ActionButton::link(Some("updates-log"), label)
    });
    let foot_h = if restart || log_link.is_some() {
        S.action_height
    } else {
        0
    };
    let room = inner.height - used - S.section_gap - foot_h - S.item_gap;

    let mut body: Vec<Box<dyn Widget>> = Vec::new();
    let body_used = if view.log_open && !view.log.is_empty() {
        body.push(Box::new(LogLines::new(view.log.iter(), w, room)));
        room
    } else {
        lists(view, state, theme, w, room, &mut body)
    };
    out.push(spacer(S.section_gap));
    out.extend(body);
    used += S.section_gap + body_used;

    if foot_h > 0 {
        let note = if restart {
            "Nach dem Update: Die Kachel „Neu starten“ im Statusmenü ist markiert, bis neu \
             gestartet wurde."
        } else {
            ""
        };
        let link_w = log_link.as_ref().map_or(0, ActionButton::width);
        let mut foot: Vec<Box<dyn Widget>> = vec![Box::new(TextLine::new(
            note,
            w - link_w - S.item_gap,
            true,
            true,
        ))];
        if let Some(link) = log_link {
            foot.push(Box::new(link));
        }
        out.push(spacer((inner.height - used - foot_h).max(S.item_gap)));
        out.push(Box::new(Container::new(
            WidgetStyle {
                flex_direction: FlexDirection::Row,
                align_items: Some(AlignItems::Center),
                gap: UiSize {
                    width: ui_length(S.item_gap as f32),
                    height: ui_length(0.0_f32),
                },
                size: UiSize {
                    width: ui_length(w as f32),
                    height: ui_length(foot_h as f32),
                },
                ..Default::default()
            },
            foot,
        )));
    }
    out
}

fn head_actions(view: &View) -> Vec<ActionButton> {
    if let Some(running) = &view.running {
        // Only updates are cancelled here; a store job on its program's
        // page.
        if !is_update(&running.job) {
            return Vec::new();
        }
        if running.cancel_requested {
            return vec![ActionButton::new(None, t!("Cancelling …"), false)];
        }
        let id = running.cancellable.then_some("updates-cancel");
        return vec![ActionButton::new(id, t!("Cancel"), false)];
    }
    let checking = view.check == CheckState::Checking;
    let mut actions = vec![ActionButton::new(
        (!checking).then_some("updates-check"),
        t!("Check now"),
        false,
    )];
    if view.can_install() {
        actions.push(ActionButton::new(
            Some("updates-install"),
            t!("Update all"),
            true,
        ));
    } else if view.install_waits() {
        actions.push(ActionButton::new(None, t!("Update all"), true));
    }
    actions
}

fn is_update(job: &Job) -> bool {
    use crate::flathub::Task;
    matches!(job, Job::Update | Job::Flathub(Task::Update { .. }))
}

fn head_text(view: &View) -> (String, String) {
    match &view.check {
        CheckState::Idle | CheckState::Checking => (
            t!("Checking …").into(),
            t!("Asking the repositories.").into(),
        ),
        CheckState::Failed(code) => (t!("Check failed").into(), text::error_message(code).into()),
        CheckState::Ready => (
            text::count(view.count()),
            view.checked_at
                .as_deref()
                .map(|t| t!("Last checked: today, {time}", time = t))
                .unwrap_or_default(),
        ),
    }
}

fn label(text: &str, width: i32, out: &mut Vec<Box<dyn Widget>>) -> i32 {
    out.push(Box::new(SectionLabel::new(text, width)));
    out.push(spacer(S.label_gap));
    S.label_height + S.label_gap
}

/// The mark of a package: the store's program when it is one.
fn package_mark(name: &str, state: &StoreState<'_>) -> Mark {
    crate::store::programs::find(&state.ui.programs, name).map_or_else(
        || Mark::letter(name),
        |p| mark(p, state.icons, super::ICON_SIZE),
    )
}

fn package_name(name: &str, state: &StoreState<'_>) -> String {
    if name == crate::flathub::BASES {
        return t!("Base of the apps from Flathub").into();
    }
    crate::store::programs::find(&state.ui.programs, name)
        .map_or_else(|| name.to_string(), |p| p.name.clone())
}

/// A package's effect as a note on its row (t!("Restart needed")).
fn effect_status(entry: &Entry, theme: &Theme, waiting: bool) -> Trailing {
    match text::effect_label(&entry.effect) {
        Some(label) => Trailing::Status(Status {
            label: label.into(),
            symbol: symbol(Symbol::Refresh, tone_color(theme, true)),
            tone: Tone::Warn,
        }),
        None if waiting => Trailing::Status(Status {
            label: "wartet".into(),
            symbol: None,
            tone: Tone::Plain,
        }),
        None => Trailing::None,
    }
}

/// What runs, what waits or is ready, and the last result; returns the
/// height used.
fn lists(
    view: &View,
    state: &StoreState<'_>,
    theme: &Theme,
    w: i32,
    room: i32,
    out: &mut Vec<Box<dyn Widget>>,
) -> i32 {
    let mut used = 0;
    let mut current: Option<&str> = None;
    if let Some(running) = &view.running {
        let percent = (running.fraction * 100.0).round() as u32;
        let phase = text::phase_label(&running.phase);
        let status = Status {
            label: if percent == 0 {
                phase.into()
            } else {
                t!("{phase} {percent}%", phase = phase, percent = percent).into()
            },
            symbol: None,
            tone: Tone::Plain,
        };
        let (heading, name, line) = match &running.job {
            Job::Update => {
                let entry = view.entries.iter().find(|e| e.name == running.item);
                current = entry.map(|e| e.name.as_str());
                let name = entry.map_or(t!("All packages"), |e| e.name.as_str());
                let line =
                    entry.map_or_else(String::new, |e| text::versions(&e.current, &e.new, 0));
                (t!("Updating"), name.to_string(), line)
            }
            Job::Install(p) => (t!("Installing"), p.clone(), String::new()),
            Job::Remove(p) => (t!("Removing"), p.clone(), String::new()),
            Job::Flathub(task) => {
                use crate::flathub::Task;
                let (heading, name) = match task {
                    Task::Install(id) => (t!("Installing"), id.clone()),
                    Task::Remove(id) => (t!("Removing"), id.clone()),
                    Task::Update { .. } => (t!("Updating"), t!("Apps from Flathub").into()),
                    Task::TurnOn | Task::TurnOff => (t!("Setting up"), "Flathub".into()),
                };
                (heading, name, String::new())
            }
            Job::Rollback(_) => (t!("Restore"), t!("Snapshot").into(), String::new()),
        };
        used += label(heading, w, out);
        let shown = package_name(&name, state);
        let summary = crate::store::programs::find(&state.ui.programs, &name)
            .filter(|_| !is_update(&running.job))
            .map_or(line, |p| p.summary.clone());
        out.push(Box::new(ItemRow::new(
            None,
            w,
            package_mark(&name, state),
            (&shown, None, &summary),
            Trailing::Progress(running.fraction as f32, status),
        )));
        out.push(spacer(S.section_gap));
        used += S.row_height + S.section_gap;
    } else if let Some(done) = &view.finished {
        let (title, detail, ok) = result_text(done, view, state);
        let sym = if ok {
            symbol(Symbol::CheckCircle, theme.palette.success)
        } else {
            symbol(Symbol::Warning, theme.palette.warning)
        };
        let notice = Notice::new(sym, &title, &detail, w);
        used += notice.height() + S.section_gap;
        out.push(Box::new(notice));
        out.push(spacer(S.section_gap));
    }

    let waiting = view.running.as_ref().is_some_and(|r| is_update(&r.job));
    let entries: Vec<&Entry> = if view.check == CheckState::Ready {
        view.entries
            .iter()
            .chain(&view.flathub)
            .filter(|e| Some(e.name.as_str()) != current)
            .collect()
    } else {
        Vec::new()
    };
    if entries.is_empty() {
        return used;
    }
    let heading = if waiting {
        t!("Waiting")
    } else {
        t!("Available")
    };
    used += label(heading, w, out);
    let fit = rows_fitting(room - used).max(1);
    // Too many: the rows that fit above the line "und … weitere".
    let shown = if entries.len() > fit {
        rows_fitting(room - used - S.row_gap - S.row_height / 2).max(1)
    } else {
        fit
    };
    let mut first = true;
    for entry in entries.iter().take(shown) {
        if !first {
            out.push(spacer(S.row_gap));
            used += S.row_gap;
        }
        first = false;
        let download = if waiting { 0 } else { entry.download };
        let flathub = view.flathub.iter().any(|e| std::ptr::eq(e, *entry));
        let name = if flathub {
            package_name(&entry.name, state)
        } else {
            entry.name.clone()
        };
        let mut line = if entry.new.is_empty() {
            text::size(download)
        } else {
            text::versions(&entry.current, &entry.new, download)
        };
        if flathub {
            line = format!("Flathub · {line}");
        }
        out.push(Box::new(ItemRow::new(
            None,
            w,
            package_mark(&entry.name, state),
            (&name, None, &line),
            effect_status(entry, theme, waiting),
        )));
        used += S.row_height;
    }
    if entries.len() > shown {
        out.push(spacer(S.row_gap));
        out.push(Box::new(TextLine::new(
            &t!("and {count} more", count = entries.len() - shown),
            w,
            false,
            true,
        )));
        used += S.row_gap + S.row_height / 2;
    }
    used
}

/// The last run's result: title, detail, success.
fn result_text(
    done: &crate::updates::Finished,
    view: &View,
    state: &StoreState<'_>,
) -> (String, String, bool) {
    use crate::flathub::Task;
    match &done.job {
        Job::Update | Job::Flathub(Task::Update { .. }) => {
            let mut detail = if done.success {
                match done.job {
                    Job::Update => text::snapshot_line(&done.snapshot, view.snapshots.as_ref()),
                    _ => String::new(),
                }
            } else {
                text::error_message(&done.code).to_string()
            };
            if let Some(effect) = text::effect_label(&done.effect) {
                detail = format!("{effect} · {detail}");
            }
            (
                text::finished_title(done.success, &done.code, done.changed.len()),
                detail,
                done.success,
            )
        }
        // The settings page tells more; here only that it happened.
        Job::Rollback(_) if done.success => (
            t!("Snapshot restored").into(),
            t!("Restart needed").into(),
            true,
        ),
        Job::Rollback(_) => (
            t!("Snapshot not restored").into(),
            text::error_message(&done.code).to_string(),
            false,
        ),
        Job::Flathub(Task::TurnOn | Task::TurnOff) => (
            "Flathub".into(),
            if done.success {
                t!("Done.").into()
            } else {
                text::error_message(&done.code).to_string()
            },
            done.success,
        ),
        Job::Install(p) | Job::Remove(p) | Job::Flathub(Task::Install(p) | Task::Remove(p)) => {
            let name = package_name(p, state);
            let verb = if matches!(done.job, Job::Install(_) | Job::Flathub(Task::Install(_))) {
                (t!("installed"), t!("not installed"))
            } else {
                (t!("removed"), t!("not removed"))
            };
            if done.success {
                (format!("{name} {}", verb.0), String::new(), true)
            } else {
                (
                    format!("{name} {}", verb.1),
                    text::error_message(&done.code).to_string(),
                    false,
                )
            }
        }
    }
}
