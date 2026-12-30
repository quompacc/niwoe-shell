//! Below a program's head: on the left its German description and other
//! programs of its category, on the right its facts and the project's
//! page. A short description leaves room for more programs, a long one
//! for fewer or none; the page looks full either way (no screenshots: there is no
//! data for them).
use super::{ids, mark, rows_fitting, spacer, StoreState, S};
use crate::store::scan::Detail;
use crate::store::Program;
use crate::updates::text;
use niwoe_i18n::t;
use niwoe_ui::effect::Symbol;
use niwoe_ui::widget::collection::{
    wrap_paragraphs, ActionButton, FactList, ItemRow, SectionLabel, Status, TextBlock, Tone,
    Trailing, WrappedLine,
};
use niwoe_ui::{
    ui_length, widget::Container, widget::Widget, AlignItems, FlexDirection, Theme, UiSize,
    WidgetStyle,
};
use std::cell::RefCell;
use std::sync::Arc;

/// Rows of similar programs shown at most.
const SIMILAR_MAX: usize = 8;

/// The body, `width` × `height`; `detail` is what pacman told, `loading`
/// while it is asked.
pub(super) fn build(
    program: &Program,
    detail: Option<&Detail>,
    loading: bool,
    (width, height): (i32, i32),
    state: &StoreState<'_>,
    theme: &Theme,
) -> Box<dyn Widget> {
    let facts = facts(program, detail, loading);
    let left_w = width - S.facts_width - S.item_gap;
    let left = Container::new(
        WidgetStyle {
            flex_direction: FlexDirection::Column,
            flex_shrink: 0.0,
            size: UiSize {
                width: ui_length(left_w.max(0) as f32),
                height: ui_length(height.max(0) as f32),
            },
            ..Default::default()
        },
        left(program, detail, (left_w, height), state, theme),
    );
    Box::new(Container::new(
        WidgetStyle {
            flex_direction: FlexDirection::Row,
            align_items: Some(AlignItems::FlexStart),
            gap: UiSize {
                width: ui_length(S.item_gap as f32),
                height: ui_length(0.0_f32),
            },
            ..Default::default()
        },
        vec![Box::new(left), Box::new(facts)],
    ))
}

fn label(text: &str, width: i32, out: &mut Vec<Box<dyn Widget>>) -> i32 {
    out.push(Box::new(SectionLabel::new(text, width)));
    out.push(spacer(S.label_gap));
    S.label_height + S.label_gap
}

/// The description, then as many similar programs as fit.
fn left(
    program: &Program,
    detail: Option<&Detail>,
    (width, height): (i32, i32),
    state: &StoreState<'_>,
    theme: &Theme,
) -> Vec<Box<dyn Widget>> {
    let similar = crate::store::programs::similar(&state.ui.programs, program);
    // The description comes first; it is cut only when it is taller than
    // the whole column (a small card and the longest texts).
    let mut out = Vec::new();
    let mut used = 0;
    if let Some(list) = detail
        .and_then(|d| d.flathub.as_ref())
        .and_then(|f| f.permissions.as_deref())
    {
        used += label(t!("May access"), width, &mut out);
        let block = TextBlock::new(access(list, width), width, height - used);
        used += block.height() + S.section_gap;
        out.push(Box::new(block));
        out.push(spacer(S.section_gap));
    }
    let about = about(program, detail);
    if !about.is_empty() && height - used > S.label_height + S.label_gap + S.row_height {
        used += label(t!("Description"), width, &mut out);
        let block = TextBlock::new(wrapped(program, about, width), width, height - used);
        used += block.height();
        out.push(Box::new(block));
    }
    if similar.is_empty() {
        return out;
    }
    if used > 0 {
        out.push(spacer(S.section_gap));
        used += S.section_gap;
    }
    let room = height - used - S.label_height - S.label_gap;
    let count = rows_fitting(room).min(similar.len()).min(SIMILAR_MAX);
    if count == 0 {
        return out;
    }
    label(
        &t!("More from {category}", category = program.category.label()),
        width,
        &mut out,
    );
    let p = theme.palette;
    for (i, other) in similar.into_iter().take(count).enumerate() {
        let trailing = if other.is_installed() {
            Trailing::Status(Status {
                label: t!("Installed").into(),
                symbol: super::symbol(Symbol::CheckCircle, p.success),
                tone: Tone::Good,
            })
        } else {
            Trailing::None
        };
        if i > 0 {
            out.push(spacer(S.row_gap));
        }
        out.push(Box::new(ItemRow::new(
            ids::similar_id(i),
            width,
            mark(other, state.icons, super::ICON_SIZE),
            (&other.name, None, &other.summary),
            trailing,
        )));
    }
    out
}

/// The description: the catalogue's, or Flathub's.
fn about<'a>(
    program: &'a Program,
    detail: Option<&'a Detail>,
) -> &'a [niwoe_catalog::extra::Paragraph] {
    match detail.and_then(|d| d.flathub.as_ref()) {
        Some(facts) => &facts.app.description,
        None => &program.about,
    }
}

/// What the program may do outside its sandbox, one per line; what leaves
/// little of the sandbox says so.
fn access(list: &[niwoe_catalog::flatpak::Permission], width: i32) -> Arc<[WrappedLine]> {
    if list.is_empty() {
        let only = t!("Only its own data and the files you open with it.");
        return wrap_paragraphs(std::iter::once((false, only)), width).into();
    }
    let mut lines: Vec<(bool, &str)> = list.iter().map(|p| (true, p.label.as_str())).collect();
    if list.iter().any(|p| p.far) {
        let far = t!("This reaches far: it is hardly shut off from the rest of the system.");
        lines.push((false, far));
    }
    wrap_paragraphs(lines, width).into()
}

/// The wrapped description: package, width, text length and the lines.
type Wrapped = Option<(String, i32, usize, Arc<[WrappedLine]>)>;

thread_local! {
    /// The description of the open page, wrapped once per width: the tree
    /// is built for every draw and hit test.
    static WRAPPED: RefCell<Wrapped> = const { RefCell::new(None) };
}

fn wrapped(
    program: &Program,
    about: &[niwoe_catalog::extra::Paragraph],
    width: i32,
) -> Arc<[WrappedLine]> {
    use niwoe_catalog::extra::Paragraph;
    let size: usize = about.iter().map(|p| p.text().len()).sum();
    WRAPPED.with(|cell| {
        let mut cell = cell.borrow_mut();
        if let Some((package, w, n, lines)) = cell.as_ref() {
            if *package == program.package && *w == width && *n == size {
                return lines.clone();
            }
        }
        let paragraphs = about
            .iter()
            .map(|p| (matches!(p, Paragraph::Bullet(_)), p.text()));
        let lines: Arc<[WrappedLine]> = wrap_paragraphs(paragraphs, width).into();
        *cell = Some((program.package.clone(), width, size, lines.clone()));
        lines
    })
}

/// The facts and, when known, the project's page.
fn facts(program: &Program, detail: Option<&Detail>, loading: bool) -> FactList {
    let waiting = if loading { "…" } else { "–" };
    let version = program
        .installed
        .as_deref()
        .or(detail.map(|d| d.version.as_str()).filter(|v| !v.is_empty()))
        .or(program.available.as_deref())
        .filter(|v| !v.is_empty())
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
    let mut rows = vec![
        (t!("Version"), version),
        (
            if program.is_installed() {
                t!("Takes up")
            } else {
                t!("Size")
            },
            size,
        ),
        (t!("License"), license),
        (t!("Category"), program.category.label().to_string()),
        (t!("Package"), program.package.clone()),
    ];
    if let Some(facts) = detail.and_then(|d| d.flathub.as_ref()) {
        if !facts.app.developer.is_empty() {
            rows.push((t!("Developer"), facts.app.developer.clone()));
        }
        if let Some(package) = &facts.package {
            rows.push((t!("Also in Arch"), package.clone()));
        }
        if facts.base_missing {
            rows.push((t!("Brings along"), t!("its base, once").into()));
        }
    } else if let Some(plan) = detail.and_then(|d| d.plan).filter(|p| p.extra > 0) {
        rows.push((
            t!("Brings along"),
            match plan.extra {
                1 => t!("1 more package").to_string(),
                n => t!("{count} more packages", count = n),
            },
        ));
    }
    let link = homepage(program, detail).map(|_| {
        Box::new(ActionButton::link(
            Some(ids::HOMEPAGE),
            t!("Project website ›"),
        )) as _
    });
    FactList::new(rows, S.facts_width, link)
}

/// The project's page: what pacman says, else the catalogue's; only http(s).
pub(crate) fn homepage<'a>(program: &'a Program, detail: Option<&'a Detail>) -> Option<&'a str> {
    detail
        .map(|d| d.homepage.as_str())
        .filter(|h| !h.is_empty())
        .or(Some(program.homepage.as_str()))
        .filter(|h| h.starts_with("https://") || h.starts_with("http://"))
}
