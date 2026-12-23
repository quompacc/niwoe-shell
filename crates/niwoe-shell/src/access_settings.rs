//! The controls of the page "Accessibility" and what they do.

use niwoe_i18n::mark;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AccessAction {
    /// In percent, one of `niwoe_config::Access::TEXT_SIZES`.
    TextSize(u32),
    HighContrast(bool),
    /// Start the magnifier.
    Magnify,
}

/// Widget id, what it does, label.
type Control = (&'static str, AccessAction, &'static str);

pub(crate) const TEXT_SIZES: [Control; 3] = [
    (
        "access-text-100",
        AccessAction::TextSize(100),
        mark!("Normal"),
    ),
    (
        "access-text-125",
        AccessAction::TextSize(125),
        mark!("Large"),
    ),
    (
        "access-text-150",
        AccessAction::TextSize(150),
        mark!("Very large"),
    ),
];

pub(crate) const HIGH_CONTRAST: [Control; 2] = [
    (
        "access-contrast-on",
        AccessAction::HighContrast(true),
        mark!("On"),
    ),
    (
        "access-contrast-off",
        AccessAction::HighContrast(false),
        mark!("Off"),
    ),
];

pub(crate) const MAGNIFIER: [Control; 1] =
    [("access-magnify", AccessAction::Magnify, mark!("Try it"))];

pub(crate) fn action_for_id(id: &str) -> Option<AccessAction> {
    TEXT_SIZES
        .iter()
        .chain(&HIGH_CONTRAST)
        .chain(&MAGNIFIER)
        .find(|(known, ..)| *known == id)
        .map(|(_, action, _)| *action)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sizes_offered_are_the_ones_the_configuration_knows() {
        let offered = TEXT_SIZES.map(|(_, action, _)| action);
        let known = niwoe_config::Access::TEXT_SIZES.map(AccessAction::TextSize);
        assert_eq!(offered, known);
    }

    #[test]
    fn every_control_is_found_by_its_id() {
        for (id, action, _) in TEXT_SIZES.iter().chain(&HIGH_CONTRAST).chain(&MAGNIFIER) {
            assert_eq!(action_for_id(id), Some(*action));
            assert_eq!(
                crate::widget_action::action_for_id(id),
                Some(crate::widget_action::WidgetAction::Access(*action))
            );
        }
        assert_eq!(action_for_id("access-other"), None);
    }
}
