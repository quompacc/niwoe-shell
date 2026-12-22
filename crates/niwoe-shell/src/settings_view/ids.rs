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
const DISPLAY_MODE_TOGGLE_IDS: [&str; 16] = [
    "display-mode-toggle-0",
    "display-mode-toggle-1",
    "display-mode-toggle-2",
    "display-mode-toggle-3",
    "display-mode-toggle-4",
    "display-mode-toggle-5",
    "display-mode-toggle-6",
    "display-mode-toggle-7",
    "display-mode-toggle-8",
    "display-mode-toggle-9",
    "display-mode-toggle-10",
    "display-mode-toggle-11",
    "display-mode-toggle-12",
    "display-mode-toggle-13",
    "display-mode-toggle-14",
    "display-mode-toggle-15",
];
const DISPLAY_SCALE_IDS: [&str; 16] = [
    "display-scale-0",
    "display-scale-1",
    "display-scale-2",
    "display-scale-3",
    "display-scale-4",
    "display-scale-5",
    "display-scale-6",
    "display-scale-7",
    "display-scale-8",
    "display-scale-9",
    "display-scale-10",
    "display-scale-11",
    "display-scale-12",
    "display-scale-13",
    "display-scale-14",
    "display-scale-15",
];
const DISPLAY_ROTATE_IDS: [&str; 16] = [
    "display-rotate-0",
    "display-rotate-1",
    "display-rotate-2",
    "display-rotate-3",
    "display-rotate-4",
    "display-rotate-5",
    "display-rotate-6",
    "display-rotate-7",
    "display-rotate-8",
    "display-rotate-9",
    "display-rotate-10",
    "display-rotate-11",
    "display-rotate-12",
    "display-rotate-13",
    "display-rotate-14",
    "display-rotate-15",
];

/// Selectable display scales, cycled by the scale button. Kept in sync with the
/// dispatch handler that computes the next value.
pub(crate) const DISPLAY_SCALE_CYCLE: &[f64] = &[1.0, 1.25, 1.5, 2.0];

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
