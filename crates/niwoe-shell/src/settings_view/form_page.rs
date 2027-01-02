/// What a page of rows remembers while it is open: how far it is scrolled
/// and which of its lists is open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct FormView {
    pub(crate) scroll: i32,
    pub(crate) open: Option<&'static str>,
}

/// The lists of the pages, by the id of what opens them.
const LISTS: [&str; 14] = [
    LIST_LANGUAGE,
    LIST_IDLE,
    LIST_SUSPEND,
    LIST_KEYBOARD,
    LIST_CURSOR_SIZE,
    LIST_DISPLAY,
    LIST_DISPLAY_MODE,
    LIST_DISPLAY_SCALE,
    LIST_SOUND_OUTPUT,
    LIST_SOUND_INPUT,
    LIST_BACKUP_EVERY,
    LIST_BACKUP_DAYS,
    LIST_BACKUP_WEEKS,
    LIST_BACKUP_MONTHS,
];
const LIST_SOUND_OUTPUT: &str = "list-sound-output";
const LIST_SOUND_INPUT: &str = "list-sound-input";

/// Dragged by the pointer; the arrow keys change it too.
pub(crate) const VOLUME_SLIDER: &str = "volume-slider";
pub(crate) const INPUT_SLIDER: &str = "input-volume-slider";

pub(crate) const BRIGHTNESS_SLIDER: &str = "brightness-slider";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SliderOf {
    Volume(Flow),
    Brightness,
}

/// What a slider sets.
pub(crate) fn slider_of(id: &str) -> Option<SliderOf> {
    match id {
        VOLUME_SLIDER => Some(SliderOf::Volume(Flow::Out)),
        INPUT_SLIDER => Some(SliderOf::Volume(Flow::In)),
        BRIGHTNESS_SLIDER => Some(SliderOf::Brightness),
        _ => None,
    }
}

/// Controls that a click does nothing to: they are dragged, or changed by
/// the arrow keys.
pub(crate) fn is_dragged(id: &str) -> bool {
    slider_of(id).is_some()
        || crate::control_center::panel_modules::gripped_by(id).is_some()
        || crate::workspace_settings::gripped_by(id).is_some()
}

const LIST_DISPLAY: &str = "list-display";
const LIST_DISPLAY_MODE: &str = "list-display-mode";
const LIST_DISPLAY_SCALE: &str = "list-display-scale";
const LIST_LANGUAGE: &str = "list-language";
const LIST_IDLE: &str = "list-idle";
const LIST_SUSPEND: &str = "list-suspend";
const LIST_KEYBOARD: &str = "list-keyboard-layout";
const LIST_CURSOR_SIZE: &str = "list-cursor-size";

pub(crate) fn list_for_id(id: &str) -> Option<&'static str> {
    LISTS.into_iter().find(|list| *list == id)
}

/// Cards of rows, as wide as the page allows, that scroll together.
fn build_form_page(ctx: &SettingsContentContext<'_>, cards: Vec<FormCard>) -> Box<dyn Widget> {
    form_page((ctx.content_w, ctx.content_h), ctx.form, cards)
}

fn form_page(
    (content_w, content_h): (u32, u32),
    form: FormView,
    cards: Vec<FormCard>,
) -> Box<dyn Widget> {
    let height = settings_group_height(content_h);
    let size = (content_w as i32, height);
    let area = ScrollArea::new(cards, form.scroll, SETTINGS_CHROME.content_pad, size);
    Box::new(Container::top_viewport(
        content_w,
        content_h,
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
    open_list_rows(ctx.form.open, id, (title, note), otherwise, choices)
}

/// [`list_rows`] for a page that is not built from the context; `open` is
/// the page's open list.
fn open_list_rows<'a>(
    open: Option<&'static str>,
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
    let open = open == Some(id);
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
    button_row_of(title, note, id, label)
}

fn button_row_of(
    title: &str,
    note: impl Into<std::borrow::Cow<'static, str>>,
    id: &'static str,
    label: &'static str,
) -> FormRow {
    let button = FormButton {
        id: Some(id),
        label: label.into(),
        primary: false,
    };
    FormRow::new(title, note, Some(Box::new(button)))
}

/// Two buttons side by side at the right edge of a row.
fn two_buttons(buttons: [(&'static str, &'static str, bool); 2]) -> Box<dyn Widget> {
    let gap = SETTINGS_CHROME.option_gap;
    let form = niwoe_tokens::Form::DEFAULT;
    let buttons = buttons
        .map(|(id, label, primary)| {
            Box::new(FormButton {
                id: Some(id),
                label: label.into(),
                primary,
            }) as Box<dyn Widget>
        })
        .into();
    side_by_side(form.control_width * 2 + gap, form.segments_height, buttons)
}

/// Controls of one row, together `width` wide, as a row has to know.
fn side_by_side(width: i32, height: i32, controls: Vec<Box<dyn Widget>>) -> Box<dyn Widget> {
    let style = WidgetStyle {
        size: UiSize {
            width: ui_length(width as f32),
            height: ui_length(height as f32),
        },
        gap: UiSize {
            width: ui_length(SETTINGS_CHROME.option_gap as f32),
            height: ui_length(0.0_f32),
        },
        align_items: Some(niwoe_ui::AlignItems::Center),
        justify_content: Some(niwoe_ui::JustifyContent::FlexEnd),
        ..Default::default()
    };
    Box::new(Container::new(style, controls))
}
