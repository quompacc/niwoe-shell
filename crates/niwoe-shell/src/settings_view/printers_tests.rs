//! The page "Drucker": every printer fits and can become the default.
//! `NIWOE_SETTINGS_PREVIEW=dir` saves it, dark and light, as PNG.
use super::*;
use crate::widget_action::{action_for_id, WidgetAction};

/// `count` printers, the first one the default, the odd ones only found.
pub(super) fn snapshot(count: usize) -> PrinterSnapshot {
    let printers: Vec<_> = (0..count)
        .map(|i| PrinterInfo {
            name: format!("Brother_DCP_L3550CDW_series_{i}"),
            enabled: true,
            accepting: Some(true),
            status: "is idle".into(),
            is_default: i == 0,
            job_count: Some(0),
            trouble: Default::default(),
            found: (i % 2 == 1).then(|| format!("dnssd://Brother{i}._ipp._tcp.local/")),
        })
        .collect();
    PrinterSnapshot {
        service: PrinterServiceState::Running,
        default_printer: printers.first().map(|printer| printer.name.clone()),
        list_available: true,
        default_available: true,
        printers,
        job_count: Some(0),
        with_driver: true,
        notice: PrinterNotice::None,
    }
}

#[test]
fn every_printer_and_both_buttons_are_reachable_in_every_language() {
    for language in niwoe_i18n::Language::ALL {
        niwoe_i18n::with_language(language, || check_page(language.code()));
    }
    assert_eq!(
        action_for_id("printer-test"),
        Some(WidgetAction::PrintTestPage)
    );
    assert_eq!(
        action_for_id("printer-search"),
        Some(WidgetAction::SearchPrinters)
    );
}

/// The page in the current language, on both sizes and in both modes.
fn check_page(language: &str) {
    let dir = std::env::var("NIWOE_SETTINGS_PREVIEW").ok();
    for (mode, config) in [
        ("dark", ThemeConfig::default()),
        ("light", super::shortcut_tests::light()),
    ] {
        for (width, height) in [(1200, 820), (1040, 700)] {
            let root = super::provider_tests::tree_with(
                width,
                height,
                SettingsCategory::Printers,
                FormView::default(),
                &super::layout_tests::SHIPPED_SHORTCUTS,
                &config,
            );
            let viewport = niwoe_ui::PixelSize { width, height };
            let layout = niwoe_ui::compute_layout(root.as_ref(), viewport).unwrap();
            let targets =
                crate::widget_traversal::reachable_targets(root.as_ref(), &layout, viewport);
            let has = |id: &str| targets.iter().any(|(target, _)| *target == id);
            assert!(!has(PRINTER_DEFAULT_IDS[0]), "the default is inert");
            for index in 0..PRINTER_DEFAULT_IDS.len() {
                let (default, remove, set_up) = (
                    PRINTER_DEFAULT_IDS[index],
                    PRINTER_REMOVE_IDS[index],
                    PRINTER_SET_UP_IDS[index],
                );
                let found = index % 2 == 1;
                assert_eq!(has(default), !found && index > 0, "{default}");
                assert_eq!(has(remove), !found, "{remove} at {width}x{height}");
                assert_eq!(has(set_up), found, "{set_up} at {width}x{height}");
                let action = action_for_id(default);
                assert_eq!(action, Some(WidgetAction::SetDefaultPrinter(index)));
                let action = action_for_id(remove);
                assert_eq!(action, Some(WidgetAction::RemovePrinter(index)));
                let action = action_for_id(set_up);
                assert_eq!(action, Some(WidgetAction::SetUpPrinter(index)));
            }
            assert!(has("printer-test") && has("printer-search") && has("printer-driver"));
            if let Some(dir) = &dir {
                super::about_tests::paint(root.as_ref(), width, height, &config)
                    .save_png(format!("{dir}/printers-{language}-{mode}-{width}.png"))
                    .unwrap();
            }
        }
    }
}
