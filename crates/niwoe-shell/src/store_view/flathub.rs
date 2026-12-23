//! The store's page "Flathub": what it is and the button that turns it on;
//! once on, what is installed from it. Its programs show in the categories
//! and the search, after Void's and marked.
use super::updates_parts::HeadTitle;
use super::{ids, mark, rows_fitting, spacer, trailing, Inner, StoreState, S};
use crate::flathub::{Source, Task};
use crate::updates::{text, Job};
use niwoe_i18n::t;
use niwoe_tokens::Controls;
use niwoe_ui::widget::collection::{
    wrap_paragraphs, ActionButton, ItemRow, ProgressBar, SectionLabel, TextBlock, TextLine,
};
use niwoe_ui::{
    ui_length, widget::Container, widget::Widget, AlignItems, FlexDirection, Theme, UiSize,
    WidgetStyle,
};

pub(super) fn build(inner: Inner, state: &StoreState<'_>, theme: &Theme) -> Vec<Box<dyn Widget>> {
    let w = inner.width;
    let source = state.ui.flathub();
    let running = state
        .updates
        .running
        .as_ref()
        .filter(|r| matches!(r.job, Job::Flathub(Task::TurnOn | Task::TurnOff)));
    let listing = crate::store::listing(state.ui);
    let installed = &listing.items;

    let mut action = match (source, running) {
        (_, Some(run)) => {
            let id = (run.cancellable && !run.cancel_requested).then_some(ids::CANCEL);
            Some(ActionButton::new(id, t!("Cancel"), false))
        }
        (Source::Off, None) => {
            let id = (!state.busy()).then_some(ids::FLATHUB_ON);
            Some(ActionButton::new(id, t!("Turn on Flathub"), true))
        }
        // With programs from it, turning it off would leave them without
        // updates: they go first.
        (Source::On, None) if installed.is_empty() => {
            let id = (!state.busy()).then_some(ids::FLATHUB_OFF);
            Some(ActionButton::new(id, t!("Turn off"), false))
        }
        _ => None,
    };
    let action_w = action.as_ref().map_or(0, ActionButton::width);
    let line = match (source, running) {
        (_, Some(run)) => text::phase_label(&run.phase).to_string(),
        (Source::On, None) => {
            let count = state.ui.programs.iter().filter(|p| p.flathub).count();
            t!(
                "Turned on · {count} apps in the categories and the search",
                count = count
            )
        }
        (Source::Off, None) => t!("Turned off").into(),
        (Source::Missing, None) if state.ui.scan.is_none() => {
            t!("Reading the package list …").into()
        }
        (Source::Missing, None) => t!("The package flatpak is not installed.").into(),
    };
    let mut head: Vec<Box<dyn Widget>> = vec![Box::new(HeadTitle::new(
        t!("Apps that Void does not have"),
        &line,
        w - action_w - S.item_gap,
    ))];
    if let Some(mut button) = action.take() {
        button.height = S.main_action_height;
        head.push(Box::new(button));
    }
    let mut out: Vec<Box<dyn Widget>> = vec![Box::new(Container::new(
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
    ))];
    let mut used = S.main_action_height;
    out.push(spacer(S.item_gap));
    used += S.item_gap;
    if running.is_some() {
        out.push(Box::new(ProgressBar {
            fraction: running.map_or(0.0, |r| r.fraction as f32),
            width: w,
        }));
        out.push(spacer(S.item_gap));
        used += Controls::TRACK_HEIGHT + S.item_gap;
    } else if let Some(failed) = state
        .updates
        .finished
        .as_ref()
        .filter(|f| !f.success && matches!(f.job, Job::Flathub(Task::TurnOn | Task::TurnOff)))
    {
        let line = TextLine::new(text::error_message(&failed.code), w, false, false);
        out.push(Box::new(line));
        out.push(spacer(S.item_gap));
        used += S.row_height / 2 + S.item_gap;
    }

    let about: &[(bool, &str)] = &[
        (false, t!("Flathub is a collection of apps by many developers. Void does not check them; every package is signed by Flathub.")),
        (true, t!("Void stays the first choice: what the store has from Void is not offered twice.")),
        (true, t!("Apps from Flathub are marked as such, and before installing their page says what they may access.")),
        (true, t!("They are installed for you alone, without a password, and are updated on the page “Updates”.")),
        (true, t!("They bring their own base. The first app can therefore take more than 1 GB; later ones share it.")),
    ];
    let lines = wrap_paragraphs(about.iter().copied(), w).into();
    let block = TextBlock::new(lines, w, inner.height - used);
    used += block.height();
    out.push(Box::new(block));

    if installed.is_empty() {
        return out;
    }
    out.push(spacer(S.section_gap));
    out.push(Box::new(SectionLabel::new(t!("Installed from Flathub"), w)));
    out.push(spacer(S.label_gap));
    used += S.section_gap + S.label_height + S.label_gap;
    for (i, program) in installed
        .iter()
        .take(rows_fitting(inner.height - used))
        .enumerate()
    {
        if i > 0 {
            out.push(spacer(S.row_gap));
        }
        out.push(Box::new(ItemRow::new(
            ids::open_id(i),
            w,
            mark(program, state.icons, super::ICON_SIZE),
            (&program.name, None, &program.summary),
            trailing(program, None, state, theme),
        )));
    }
    out
}
