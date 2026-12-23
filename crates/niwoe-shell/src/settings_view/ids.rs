const PINNED_UP_IDS: [&str; 16] = [
    "pinned-move-up-0",
    "pinned-move-up-1",
    "pinned-move-up-2",
    "pinned-move-up-3",
    "pinned-move-up-4",
    "pinned-move-up-5",
    "pinned-move-up-6",
    "pinned-move-up-7",
    "pinned-move-up-8",
    "pinned-move-up-9",
    "pinned-move-up-10",
    "pinned-move-up-11",
    "pinned-move-up-12",
    "pinned-move-up-13",
    "pinned-move-up-14",
    "pinned-move-up-15",
];
const PINNED_DN_IDS: [&str; 16] = [
    "pinned-move-dn-0",
    "pinned-move-dn-1",
    "pinned-move-dn-2",
    "pinned-move-dn-3",
    "pinned-move-dn-4",
    "pinned-move-dn-5",
    "pinned-move-dn-6",
    "pinned-move-dn-7",
    "pinned-move-dn-8",
    "pinned-move-dn-9",
    "pinned-move-dn-10",
    "pinned-move-dn-11",
    "pinned-move-dn-12",
    "pinned-move-dn-13",
    "pinned-move-dn-14",
    "pinned-move-dn-15",
];
const PINNED_RM_IDS: [&str; 16] = [
    "pinned-remove-0",
    "pinned-remove-1",
    "pinned-remove-2",
    "pinned-remove-3",
    "pinned-remove-4",
    "pinned-remove-5",
    "pinned-remove-6",
    "pinned-remove-7",
    "pinned-remove-8",
    "pinned-remove-9",
    "pinned-remove-10",
    "pinned-remove-11",
    "pinned-remove-12",
    "pinned-remove-13",
    "pinned-remove-14",
    "pinned-remove-15",
];
const PINNED_ADD_IDS: [&str; 16] = [
    "pinned-add-app-0",
    "pinned-add-app-1",
    "pinned-add-app-2",
    "pinned-add-app-3",
    "pinned-add-app-4",
    "pinned-add-app-5",
    "pinned-add-app-6",
    "pinned-add-app-7",
    "pinned-add-app-8",
    "pinned-add-app-9",
    "pinned-add-app-10",
    "pinned-add-app-11",
    "pinned-add-app-12",
    "pinned-add-app-13",
    "pinned-add-app-14",
    "pinned-add-app-15",
];
const DISPLAY_SELECT_IDS: [&str; DISPLAY_OUTPUT_MAX] = [
    "display-select-0",
    "display-select-1",
    "display-select-2",
    "display-select-3",
    "display-select-4",
    "display-select-5",
    "display-select-6",
    "display-select-7",
    "display-select-8",
    "display-select-9",
    "display-select-10",
    "display-select-11",
    "display-select-12",
    "display-select-13",
    "display-select-14",
    "display-select-15",
];

const DISPLAY_PRIMARY_IDS: [&str; 16] = [
    "display-primary-0",
    "display-primary-1",
    "display-primary-2",
    "display-primary-3",
    "display-primary-4",
    "display-primary-5",
    "display-primary-6",
    "display-primary-7",
    "display-primary-8",
    "display-primary-9",
    "display-primary-10",
    "display-primary-11",
    "display-primary-12",
    "display-primary-13",
    "display-primary-14",
    "display-primary-15",
];
/// The scales of a monitor, in thousandths.
const DISPLAY_SCALES: [(&str, u32); 5] = [
    ("display-zoom-100", 1000),
    ("display-zoom-125", 1250),
    ("display-zoom-150", 1500),
    ("display-zoom-175", 1750),
    ("display-zoom-200", 2000),
];

/// How a monitor can be turned, with niri's word for it.
const DISPLAY_TURNS: [(&str, &str, &str); 4] = [
    ("display-turn-0", "Normal", "0°"),
    ("display-turn-90", "90", "90°"),
    ("display-turn-180", "180", "180°"),
    ("display-turn-270", "270", "270°"),
];

/// Scale or rotation of the chosen monitor.
pub(crate) fn display_action_for_id(id: &str) -> Option<crate::widget_action::WidgetAction> {
    use crate::widget_action::WidgetAction;
    let scale = DISPLAY_SCALES.iter().find(|(other, _)| *other == id);
    let turn = DISPLAY_TURNS.iter().find(|(other, ..)| *other == id);
    scale
        .map(|(_, millis)| WidgetAction::SetOutputScale(*millis))
        .or(turn.map(|(_, turn, _)| WidgetAction::SetOutputTransform(turn)))
}

// At most 16 outputs × 256 modes; initialized once, stable keyboard/pointer IDs.
fn display_mode_option_id(output: usize, mode: usize) -> Option<&'static str> {
    static IDS: std::sync::OnceLock<[[&'static str; DISPLAY_MODE_OPTION_MAX]; DISPLAY_OUTPUT_MAX]> =
        std::sync::OnceLock::new();
    IDS.get_or_init(|| {
        std::array::from_fn(|output| {
            std::array::from_fn(|mode| {
                let id = format!("display-mode-select-{output}-{mode}");
                &*Box::leak(id.into_boxed_str())
            })
        })
    })
    .get(output)
    .and_then(|ids| ids.get(mode))
    .copied()
}
