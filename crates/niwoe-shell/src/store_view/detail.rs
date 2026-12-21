//! A program's page: its mark, name, summary and source ("signiert"), the
//! one main action, the facts, the description and where it comes from.
//! Its details are fetched once when the page opens (`store::scan`).
use super::{ids, mark, spacer, symbol, Inner, StoreState, S};
use crate::store::scan::DetailState;
use crate::store::Program;
use crate::updates::text;
use niwoe_tokens::{Controls, Spacing, Typography};
use niwoe_ui::effect::{measure_text, paint_image_contain, paint_text, truncate_to_fit, Symbol};
use niwoe_ui::widget::collection::{
    cell_width, grid, ActionButton, Fact, Mark, ProgressBar, SectionLabel, TextLine,
};
use niwoe_ui::{
    style::Color, ui_length, widget::Container, widget::Widget, AlignItems, FlexDirection, Rect,
    Theme, UiSize, WidgetState, WidgetStyle,
};
use std::sync::Arc;
use tiny_skia::{Pixmap, PixmapMut};

const CAPTION: f32 = Typography::DEFAULT.caption_size as f32;
const BODY: f32 = Typography::DEFAULT.body_size as f32;
const TITLE: f32 = Typography::DEFAULT.title_size as f32;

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
    let running = state.running_for(&program.package);

    // The head: mark, name, summary, source; the action on the right.
    let mut actions: Vec<ActionButton> = Vec::new();
    let mut note = String::new();
    if let Some(run) = running {
        if run.cancellable && !run.cancel_requested {
            actions.push(ActionButton::new(Some(ids::CANCEL), "Abbrechen", false));
        }
        // No "0 %" while the password is asked for.
        note = match (run.fraction * 100.0).round() as u32 {
            0 => text::phase_label(&run.phase).to_string(),
            percent => format!("{} {percent} %", text::phase_label(&run.phase)),
        };
    } else if program.is_installed() {
        if program.app.is_some() {
            actions.push(ActionButton::new(Some(ids::LAUNCH), "Öffnen", true));
        }
        let remove = (!state.busy()).then_some(ids::REMOVE);
        actions.push(ActionButton::new(remove, "Entfernen", false));
    } else if program.available.is_some() {
        let install = (!state.busy()).then_some(ids::INSTALL);
        if state.updates.check == crate::updates::CheckState::Checking {
            note = "Erst nach der Prüfung auf Updates".into();
        }
        let mut button = ActionButton::new(install, "Installieren", true);
        button.symbol = symbol(Symbol::Download, p.on_accent());
        actions.push(button);
        if let Some(plan) = detail.and_then(|d| d.plan).filter(|_| note.is_empty()) {
            note = format!("{} Download", text::size(plan.download));
        }
    }
    let source = detail.filter(|d| !d.repository.is_empty()).map(|d| {
        let signed = state.ui.signed(&d.repository);
        let label = niwoe_catalog::source_label(&d.repository);
        if signed {
            (format!("{label}, signiert"), true)
        } else {
            (format!("{label}, nicht signiert"), false)
        }
    });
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
    } else if let Some(done) = state
        .updates
        .finished
        .as_ref()
        .filter(|f| f.job.package() == Some(program.package.as_str()))
    {
        let line = if done.success {
            match (&done.job, program.is_installed()) {
                (crate::updates::Job::Remove(_), false) => "Entfernt.".to_string(),
                (crate::updates::Job::Install(_), true) => {
                    "Installiert. Es steht jetzt auch im Hub unter „Alle Programme“.".into()
                }
                _ => "Fertig.".into(),
            }
        } else {
            text::error_message(&done.code).to_string()
        };
        out.push(spacer(S.item_gap));
        out.push(Box::new(TextLine::new(&line, inner.width, false, false)));
        used += S.item_gap + BODY as i32 + Spacing::DEFAULT.md;
    }

    // The facts.
    let waiting = if loading { "…" } else { "–" };
    let version = program
        .installed
        .as_deref()
        .or(detail.map(|d| d.version.as_str()).filter(|v| !v.is_empty()))
        .or(program.available.as_deref())
        .unwrap_or(waiting)
        .to_string();
    let size = detail
        .filter(|d| d.installed_size > 0)
        .map_or_else(|| waiting.to_string(), |d| text::size(d.installed_size));
    let license = detail
        .map(|d| d.license.as_str())
        .filter(|l| !l.is_empty())
        .unwrap_or(waiting)
        .to_string();
    let fact_w = cell_width(inner.width, S.fact_columns, S.item_gap);
    let size_label = if program.is_installed() {
        "Belegt"
    } else {
        "Belegt nach der Installation"
    };
    let facts: Vec<Box<dyn Widget>> = vec![
        Box::new(Fact::new("Version", &version, fact_w)),
        Box::new(Fact::new(size_label, &size, fact_w)),
        Box::new(Fact::new("Lizenz", &license, fact_w)),
        Box::new(Fact::new("Kategorie", program.category.label(), fact_w)),
    ];
    out.push(spacer(S.section_gap));
    out.push(Box::new(grid(
        S.fact_columns as usize,
        S.item_gap,
        0,
        facts,
    )));
    used += S.section_gap + S.fact_height;

    // The description: the catalogue's words, then the package's own.
    out.push(spacer(S.section_gap));
    out.push(Box::new(SectionLabel::new("Beschreibung", inner.width)));
    out.push(spacer(S.label_gap));
    out.push(Box::new(TextLine::new(
        &program.summary,
        inner.width,
        false,
        false,
    )));
    used += S.section_gap + S.label_height + S.label_gap + BODY as i32 + Spacing::DEFAULT.md;
    if let Some(d) =
        detail.filter(|d| !d.description.is_empty() && d.description != program.summary)
    {
        out.push(Box::new(TextLine::new(
            &format!("Aus dem Paket: {}", d.description),
            inner.width,
            false,
            true,
        )));
        used += BODY as i32 + Spacing::DEFAULT.md;
    }

    // At the bottom: the package, what it brings along, the project's page.
    let mut facts = format!("Paket: {}", program.package);
    if let Some(plan) = detail.and_then(|d| d.plan).filter(|p| p.extra > 0) {
        facts.push_str(&match plan.extra {
            1 => "   ·   Zieht 1 weiteres Paket nach".to_string(),
            n => format!("   ·   Zieht {n} weitere Pakete nach"),
        });
    }
    let mut footer: Vec<Box<dyn Widget>> = Vec::new();
    let link = detail
        .filter(|d| d.homepage.starts_with("https://") || d.homepage.starts_with("http://"))
        .map(|_| ActionButton::link(Some(ids::HOMEPAGE), "Webseite des Projekts ›"));
    let link_w = link.as_ref().map_or(0, ActionButton::width);
    footer.push(Box::new(TextLine::new(
        &facts,
        inner.width - link_w - S.item_gap,
        true,
        true,
    )));
    if let Some(link) = link {
        footer.push(Box::new(link));
    }
    out.push(spacer(
        (inner.height - used - S.action_height).max(S.section_gap),
    ));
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
        footer,
    )));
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
