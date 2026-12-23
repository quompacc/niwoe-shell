#[test]
fn panel_global_activation_point_follows_the_bar() {
    assert_eq!(
        panel_global_activation_point((938.2, 20.7), 800),
        crate::status_notifier::ActivationPoint { x: 938, y: 21 }
    );
    crate::bar_place::with_layout(niwoe_config::DesktopLayout::Compact, || {
        assert_eq!(
            panel_global_activation_point((938.2, 20.7), 800),
            crate::status_notifier::ActivationPoint { x: 938, y: 777 }
        );
    });
}


#[test]
fn a_bar_click_keeps_only_the_popup_it_toggles() {
    use super::{click_keeps, BarPopup};
    use crate::ClickAction;
    let popups = [
        BarPopup::Calendar,
        BarPopup::Workspaces,
        BarPopup::StatusMenu,
        BarPopup::Audio,
    ];
    for (action, kept) in [
        (ClickAction::Clock, Some(BarPopup::Calendar)),
        (ClickAction::ToggleWorkspacePopup, Some(BarPopup::Workspaces)),
        (ClickAction::ToggleNetworkPopup, Some(BarPopup::StatusMenu)),
        (ClickAction::ToggleSessionMenu, Some(BarPopup::StatusMenu)),
        (ClickAction::ToggleAudioPopup, Some(BarPopup::Audio)),
        (ClickAction::TakeScreenshot, None),
        (ClickAction::SwitchWorkspace(2), None),
    ] {
        for popup in popups {
            assert_eq!(click_keeps(&action, popup), kept == Some(popup), "{action:?} {popup:?}");
        }
    }
}

#[test]
fn bar_buttons_that_open_the_hub_only_close_it() {
    use super::opens_the_hub;
    use crate::ClickAction;
    for action in [
        ClickAction::ToggleLauncher,
        ClickAction::OpenHubSearch,
        ClickAction::ToggleSettings,
    ] {
        assert!(opens_the_hub(&action), "{action:?}");
    }
    for action in [
        ClickAction::ToggleSessionMenu,
        ClickAction::ToggleNetworkPopup,
        ClickAction::ToggleNotificationHistory,
        ClickAction::Clock,
        ClickAction::SwitchWorkspace(2),
    ] {
        assert!(!opens_the_hub(&action), "{action:?}");
    }
}
