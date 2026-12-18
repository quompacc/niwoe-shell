#[test]
fn panel_global_activation_point_uses_top_panel_y() {
    assert_eq!(
        panel_global_activation_point((938.2, 20.7), Some(800)),
        crate::status_notifier::ActivationPoint { x: 938, y: 21 }
    );
    assert_eq!(
        panel_global_activation_point((938.2, 20.7), None),
        crate::status_notifier::ActivationPoint { x: 938, y: 21 }
    );
}

