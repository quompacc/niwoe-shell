//! A program's page: its mark, name, German summary and source
//! ("signiert") with the one main action; below it the body
//! (`detail_body`): description, more of the category, the facts. Its
//! details are fetched once when the page opens (`store::scan`).
use super::{detail_body, ids, mark, spacer, symbol, Inner, StoreState, S};
use crate::store::scan::DetailState;
use crate::store::Program;
use crate::updates::text;
use niwoe_i18n::t;
use niwoe_tokens::{Controls, Spacing, Typography};
use niwoe_ui::effect::{measure_text, paint_image_contain, paint_text, truncate_to_fit, Symbol};
use niwoe_ui::widget::collection::{ActionButton, Mark, ProgressBar, TextLine};
use niwoe_ui::{
    style::Color, ui_length, widget::Container, widget::Widget, AlignItems, FlexDirection, Rect,
    Theme, UiSize, WidgetState, WidgetStyle,
};
use std::sync::Arc;
use tiny_skia::{Pixmap, PixmapMut};

const CAPTION: f32 = Typography::DEFAULT.caption_size as f32;
const BODY: f32 = Typography::DEFAULT.body_size as f32;
const TITLE: f32 = Typography::DEFAULT.title_size as f32;

/// Why a program stays: what needs it.
fn needed_note(by: &[String]) -> Option<String> {
    let ours = |name: &String| name.starts_with("niwoe-");
    let first = by.first()?;
    Some(match by.len() {
        _ if by.iter().any(ours) => t!("Part of NIWOE").into(),
        1 => t!("Needed by {package}", package = first),
        n => t!(
            "Needed by {package} and {count} more",
            package = first,
            count = n - 1
        ),
    })
}

pub(super) fn build(
    program: &Program,
    inner: Inner,
    state: &StoreState<'_>,
    theme: &Theme,
) -> Vec<Box<dyn Widget>> {
    let p = theme.palette;
    let detail = match state.ui.details.get(&program.package) {
        Some(DetailState::Ready(detail)) => Some(detail),
        _ => None,
    };
    let loading = matches!(
        state.ui.details.get(&program.package),
        None | Some(DetailState::Loading)
    );
    // Arch's package of the same program; a job on it shows here too.
    let package = detail
        .and_then(|d| d.flathub.as_ref())
        .and_then(|f| f.package.as_deref());
    let running = state
        .running_for(&program.package)
        .or_else(|| state.running_for(package?));

    // The head: mark, name, summary, source; the action on the right.
    let mut actions: Vec<ActionButton> = Vec::new();
    let mut note = String::new();
    if let Some(run) = running {
        if run.cancellable && !run.cancel_requested {
            actions.push(ActionButton::new(Some(ids::CANCEL), t!("Cancel"), false));
        }
        // No "0 %" while the password is asked for.
        note = match (run.fraction * 100.0).round() as u32 {
            0 => text::phase_label(&run.phase).to_string(),
            percent => t!(
                "{phase} {percent}%",
                phase = text::phase_label(&run.phase),
                percent = percent
            ),
        };
    } else if program.is_installed() {
        if program.app.is_some() {
            actions.push(ActionButton::new(Some(ids::LAUNCH), t!("Open"), true));
        }
        // Asked before the password, not after it.
        let needed = detail.and_then(|d| needed_note(&d.needed_by));
        let free = needed.is_none() && !state.busy();
        let remove = free.then_some(ids::REMOVE);
        note = needed.unwrap_or_default();
        actions.push(ActionButton::new(remove, t!("Remove"), false));
    } else if program.available.is_some() {
        // From Flathub only once the page can say what it may access.
        let known = !program.flathub
            || detail
                .and_then(|d| d.flathub.as_ref())
                .is_some_and(|f| f.permissions.is_some());
        let install = (known && !state.busy()).then_some(ids::INSTALL);
        if !known {
            note = if loading {
                t!("Asking Flathub …").into()
            } else {
                t!("Flathub cannot be reached").into()
            };
        } else if state.updates.check == crate::updates::CheckState::Checking {
            note = t!("After the check for updates").into();
        }
        if package.is_some() {
            // Arch comes first; Flathub's stays possible.
            actions.push(ActionButton::new(install, t!("From Flathub"), false));
            note = t!("Arch has it too").into();
        }
        let (id, label) = match package {
            Some(_) => (
                (!state.busy()).then_some(ids::INSTALL_PACKAGE),
                t!("Install from Arch"),
            ),
            None => (install, t!("Install")),
        };
        let mut button = ActionButton::new(id, label, true);
        button.symbol = symbol(Symbol::Download, p.on_accent());
        actions.push(button);
        if let Some(plan) = detail.and_then(|d| d.plan).filter(|_| note.is_empty()) {
            note = t!("{size} download", size = text::size(plan.download));
        }
    }
    let source = detail.filter(|d| !d.repository.is_empty()).map(|d| {
        let signed = state.ui.signed(&d.repository);
        let label = niwoe_catalog::source_label(&d.repository);
        if signed {
            (t!("{source}, signed", source = label), true)
        } else {
            (t!("{source}, not signed", source = label), false)
        }
    });
    let source = match detail.and_then(|d| d.flathub.as_ref()) {
        Some(facts) if facts.app.verified => {
            Some((t!("Flathub, from its own developers").to_string(), true))
        }
        Some(_) => Some((
            t!("Flathub, not confirmed by its developers").to_string(),
            false,
        )),
        None => source,
    };
    // The head's buttons are as tall as in the draft.
    for action in &mut actions {
        action.height = S.main_action_height;
    }
    let actions_w: i32 = actions.iter().map(ActionButton::width).sum::<i32>()
        + Spacing::DEFAULT.sm * actions.len().saturating_sub(1) as i32;
    let actions_w = actions_w.max(measure_text(&note, CAPTION).0);
    let head = DetailHead::new(
        mark(
            program,
            state.icons,
            niwoe_tokens::Hub::DEFAULT.tile_icon_size as u32,
        ),
        (&program.name, &program.summary),
        source.as_ref().map(|(text, signed)| {
            let (sym, color) = if *signed {
                (Symbol::Shield, p.success)
            } else {
                (Symbol::Warning, p.warning)
            };
            (text.as_str(), symbol(sym, color), color)
        }),
        inner.width - actions_w - S.item_gap,
    );
    let mut right: Vec<Box<dyn Widget>> = vec![Box::new(Container::row(
        Spacing::DEFAULT.sm,
        actions
            .into_iter()
            .map(|a| Box::new(a) as Box<dyn Widget>)
            .collect(),
    ))];
    if !note.is_empty() {
        right.push(Box::new(TextLine::new(&note, actions_w, true, true)));
    }
    let right = Container::new(
        WidgetStyle {
            flex_direction: FlexDirection::Column,
            align_items: Some(AlignItems::FlexEnd),
            gap: UiSize {
                width: ui_length(0.0_f32),
                height: ui_length(Spacing::DEFAULT.xs as f32),
            },
            ..Default::default()
        },
        right,
    );
    let mut out: Vec<Box<dyn Widget>> = vec![Box::new(Container::row(
        S.item_gap,
        vec![Box::new(head), Box::new(right)],
    ))];
    let mut used = S.detail_icon_size;
    if let Some(run) = running {
        out.push(spacer(S.item_gap));
        out.push(Box::new(ProgressBar {
            fraction: run.fraction as f32,
            width: inner.width,
        }));
        used += S.item_gap + Controls::TRACK_HEIGHT;
    } else if let Some(done) = state.updates.finished.as_ref().filter(|f| {
        let of = f.job.package();
        of.is_some() && (of == Some(program.package.as_str()) || of == package)
    }) {
        let line = if done.success {
            use crate::flathub::Task;
            use crate::updates::Job;
            match (&done.job, program.is_installed()) {
                (Job::Remove(_) | Job::Flathub(Task::Remove(_)), false) => {
                    t!("Removed.").to_string()
                }
                (Job::Install(_) | Job::Flathub(Task::Install(_)), true) => t!("Installed").into(),
                _ => t!("Done.").into(),
            }
        } else {
            match done.code.as_str() {
                "cancelled" => t!("Cancelled.").to_string(),
                code => text::error_message(code).to_string(),
            }
        };
        out.push(spacer(S.item_gap));
        out.push(Box::new(TextLine::new(&line, inner.width, false, false)));
        used += S.item_gap + BODY as i32 + Spacing::DEFAULT.md;
    }

    out.push(spacer(S.section_gap));
    used += S.section_gap;
    out.push(detail_body::build(
        program,
        detail,
        loading,
        (inner.width, inner.height - used),
        state,
        theme,
    ));
    out
}

/// Mark, name, summary and source of the page's program.
struct DetailHead {
    width: i32,
    mark: Mark,
    name: Box<str>,
    summary: Box<str>,
    source: Option<(Box<str>, Option<Arc<Pixmap>>, Color)>,
}

impl DetailHead {
    fn new(
        mark: Mark,
        (name, summary): (&str, &str),
        source: Option<(&str, Option<Arc<Pixmap>>, Color)>,
        width: i32,
    ) -> Self {
        let room = width - S.detail_icon_size - S.item_pad;
        Self {
            width,
            mark,
            name: truncate_to_fit(name, room, TITLE + 2.0).into(),
            summary: truncate_to_fit(summary, room, BODY).into(),
            source: source.map(|(t, s, c)| (truncate_to_fit(t, room, CAPTION).into(), s, c)),
        }
    }
}

impl Widget for DetailHead {
    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            flex_shrink: 0.0,
            size: UiSize {
                width: ui_length(self.width.max(0) as f32),
                height: ui_length(S.detail_icon_size as f32),
            },
            ..Default::default()
        }
    }
    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, _: WidgetState) {
        let p = theme.palette;
        let side = S.detail_icon_size;
        let boxed = Rect {
            x: area.x,
            y: area.y,
            width: side,
            height: side,
        };
        let soft = Color {
            a: niwoe_tokens::Hub::DEFAULT.accent_alpha,
            ..p.accent
        };
        crate::glass_kit::fill(canvas, boxed, soft, niwoe_tokens::Hub::DEFAULT.tile_radius);
        match &self.mark {
            Mark::Image(image) => {
                let inner = side * 2 / 3;
                paint_image_contain(
                    canvas,
                    image,
                    Rect {
                        x: boxed.x + (side - inner) / 2,
                        y: boxed.y + (side - inner) / 2,
                        width: inner,
                        height: inner,
                    },
                );
            }
            Mark::Letter(letter) => {
                let size = Typography::DEFAULT.display_size as f32;
                let w = measure_text(letter, size).0;
                crate::glass_kit::text_at(
                    canvas,
                    letter,
                    boxed.x + (side - w) / 2,
                    boxed,
                    size,
                    p.accent,
                );
            }
        }
        let x = boxed.x + side + S.item_pad;
        let line = |y: i32, h: f32| Rect {
            x,
            y,
            width: area.width - side - S.item_pad,
            height: h as i32 + Spacing::DEFAULT.sm,
        };
        let name = line(area.y + Spacing::DEFAULT.xs, TITLE + 2.0);
        crate::glass_kit::text_at(canvas, &self.name, x, name, TITLE + 2.0, p.text);
        let summary = line(name.y + name.height, BODY);
        crate::glass_kit::text_at(canvas, &self.summary, x, summary, BODY, p.text_dim);
        if let Some((text, icon, color)) = &self.source {
            let row = line(summary.y + summary.height, CAPTION);
            let mut tx = x;
            if let Some(icon) = icon {
                let s = Controls::SYMBOL_SIZE as i32 - 2;
                paint_image_contain(
                    canvas,
                    icon,
                    Rect {
                        x: tx,
                        y: row.y + (row.height - s) / 2,
                        width: s,
                        height: s,
                    },
                );
                tx += s + Spacing::DEFAULT.sm;
            }
            let (ascent, descent) = niwoe_ui::effect::ui_line_metrics(CAPTION);
            let baseline = (row.y as f32 + (row.height as f32 + ascent + descent) / 2.0).round();
            paint_text(canvas, text, tx, baseline as i32, CAPTION, *color);
        }
    }
}
