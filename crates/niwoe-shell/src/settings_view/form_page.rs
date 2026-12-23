/// What a page of rows remembers while it is open: how far it is scrolled
/// and which of its lists is open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct FormView {
    pub(crate) scroll: i32,
    pub(crate) open: Option<&'static str>,
}

/// The lists of the pages, by the id of what opens them.
const LISTS: [&str; 9] = [
    LIST_LANGUAGE,
    LIST_IDLE,
    LIST_KEYBOARD,
    LIST_CURSOR_SIZE,
    LIST_DISPLAY,
    LIST_DISPLAY_MODE,
    LIST_DISPLAY_SCALE,
    LIST_SOUND_OUTPUT,
    LIST_SOUND_INPUT,
];
const LIST_SOUND_OUTPUT: &str = "list-sound-output";
const LIST_SOUND_INPUT: &str = "list-sound-input";

/// Dragged by the pointer; the arrow keys change it too.
pub(crate) const VOLUME_SLIDER: &str = "volume-slider";

const LIST_DISPLAY: &str = "list-display";
const LIST_DISPLAY_MODE: &str = "list-display-mode";
const LIST_DISPLAY_SCALE: &str = "list-display-scale";
const LIST_LANGUAGE: &str = "list-language";
const LIST_IDLE: &str = "list-idle";
const LIST_KEYBOARD: &str = "list-keyboard-layout";
const LIST_CURSOR_SIZE: &str = "list-cursor-size";

pub(crate) fn list_for_id(id: &str) -> Option<&'static str> {
    LISTS.into_iter().find(|list| *list == id)
}

/// Cards of rows, as wide as the page allows, that scroll together.
fn build_form_page(ctx: &SettingsContentContext<'_>, cards: Vec<FormCard>) -> Box<dyn Widget> {
    let height = settings_group_height(ctx.content_h);
    let size = (ctx.content_w as i32, height);
    let area = ScrollArea::new(cards, ctx.form.scroll, SETTINGS_CHROME.content_pad, size);
    Box::new(Container::top_viewport(
        ctx.content_w,
        ctx.content_h,
        0,
        0,
        0,
        vec![Box::new(area)],
    ))
}

fn form_card(
    ctx: &SettingsContentContext<'_>,
    heading: impl Into<std::borrow::Cow<'static, str>>,
    rows: impl IntoIterator<Item = FormRow>,
) -> FormCard {
    FormCard::new(heading, rows, settings_group_width(ctx.content_w))
}

/// A row with two to four choices side by side.
fn segment_row<'a>(
    title: impl Into<Box<str>>,
    note: impl Into<std::borrow::Cow<'static, str>>,
    choices: impl IntoIterator<Item = (&'static str, &'a str, bool)>,
) -> FormRow {
    FormRow::new(title, note, Some(Box::new(Segments::new(choices))))
}

/// A row that is on or off. `options` are its two actions, in any order.
fn switch_row(
    title: &'static str,
    note: impl Into<std::borrow::Cow<'static, str>>,
    options: &[(&'static str, bool, &'static str); 2],
    on: bool,
) -> FormRow {
    let [first, second] = options;
    let ids = if first.1 {
        [first.0, second.0]
    } else {
        [second.0, first.0]
    };
    FormRow::new(title, note, Some(Box::new(Switch { on, ids })))
}

/// A row whose choices are in a list, and the list when it is open.
/// `otherwise` names what is set when it is none of them.
fn list_rows<'a>(
    ctx: &SettingsContentContext<'_>,
    id: &'static str,
    (title, note): (&'static str, &'static str),
    otherwise: &str,
    choices: impl IntoIterator<Item = (&'static str, &'a str, bool)>,
) -> Vec<FormRow> {
    let choices: Vec<_> = choices.into_iter().collect();
    let chosen = choices
        .iter()
        .find(|(_, _, chosen)| *chosen)
        .map_or(otherwise, |(_, label, _)| label);
    let open = ctx.form.open == Some(id);
    let control = Box::new(DropDown::new(id, chosen, open));
    let mut rows = vec![FormRow::new(title, note, Some(control))];
    if open {
        rows.push(FormRow::list(choices.into_iter().map(
            |(id, label, chosen)| ListOption::new(id, label, chosen),
        )));
    }
    rows
}

fn button_row(title: &'static str, note: &'static str, id: &'static str, label: &'static str) -> FormRow {
    let button = FormButton {
        id: Some(id),
        label: label.into(),
        primary: false,
    };
    FormRow::new(title, note, Some(Box::new(button)))
}
