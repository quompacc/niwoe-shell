use super::layout_tests::test_tree_with_display;
use super::*;

fn output(index: usize, x: i32, y: i32) -> OutputWorkspaceState {
    OutputWorkspaceState {
        output_id: index as u32,
        output_name: Some(format!("DP-{}", index + 1)),
        focused: index == 0,
        x,
        y,
        width: 3840,
        height: 2160,
        scale_millis: 1500,
        modes: vec![OutputModeState {
            width: 3840,
            height: 2160,
            refresh_millihz: Some(60_000),
            current: true,
            preferred: true,
        }],
        ..Default::default()
    }
}

/// Ids and areas of everything reachable on the page.
fn targets(
    (width, height): (u32, u32),
    outputs: &[OutputWorkspaceState],
    pages: DisplayPages,
) -> Vec<(&'static str, Rect)> {
    let root = test_tree_with_display(
        width,
        height,
        SettingsCategory::Display,
        &[],
        0,
        outputs,
        None,
        pages,
        None,
    );
    let viewport = niwoe_ui::PixelSize { width, height };
    let layout = niwoe_ui::compute_layout(root.as_ref(), viewport).unwrap();
    super::card_tests::assert_card_holds_content(root.as_ref(), &layout, "display_map_tests.rs");
    crate::widget_traversal::focus_targets(root.as_ref(), &layout, viewport)
}

fn area(targets: &[(&'static str, Rect)], id: &str) -> Option<Rect> {
    targets.iter().find(|(t, _)| *t == id).map(|(_, r)| *r)
}

#[test]
fn the_picture_and_every_control_fit_also_during_a_preview() {
    for size in [(1200, 820), (1040, 700)] {
        for second in [(2560, 0), (0, 1440)] {
            let outputs = [output(0, 0, 0), output(1, second.0, second.1)];
            for trial in [None, Some(12)] {
                let pages = DisplayPages {
                    output: 1,
                    trial_in_tests: trial,
                    ..Default::default()
                };
                let found = targets(size, &outputs, pages);
                let mut ids = vec![
                    "display-select-0",
                    "display-select-1",
                    "display-mode-toggle-1",
                    "display-primary-1",
                    "display-scale-1",
                    "display-rotate-1",
                ];
                if trial.is_some() {
                    ids.extend(["display-keep", "display-revert"]);
                } else {
                    ids.extend(["display-side-left", "display-side-right"]);
                    ids.extend(["display-side-above", "display-side-below"]);
                }
                for id in ids {
                    let area =
                        area(&found, id).unwrap_or_else(|| panic!("{id} {size:?} {trial:?}"));
                    assert!(area.width > 40 && area.height > 40 - 1, "{id}: {area:?}");
                    assert!(crate::widget_action::action_for_id(id).is_some(), "{id}");
                }
            }
        }
    }
}

#[test]
fn the_picture_shows_the_arrangement_and_follows_the_pointer() {
    let size = (1200, 820);
    let outputs = [output(0, 2560, 0), output(1, 0, 0)];
    let still = targets(size, &outputs, DisplayPages::default());
    let (first, second) = (
        area(&still, "display-select-0").unwrap(),
        area(&still, "display-select-1").unwrap(),
    );
    assert!(second.x + second.width < first.x && first.y == second.y);
    let drag = DisplayDrag {
        output: 0,
        start: (0, 0),
        dx: -30,
        dy: 9,
    };
    let pages = DisplayPages {
        drag: Some(drag),
        ..Default::default()
    };
    let moved = area(&targets(size, &outputs, pages), "display-select-0").unwrap();
    assert_eq!((moved.x, moved.y), (first.x - 30, first.y + 9));
    assert!(drag.moved());
    assert!(!DisplayDrag {
        dx: 1,
        dy: -1,
        ..drag
    }
    .moved());
}

#[test]
fn one_monitor_has_no_picture_and_one_that_is_off_is_left_out() {
    let mut off = output(1, 0, 0);
    (off.width, off.height) = (0, 0);
    for outputs in [vec![output(0, 0, 0)], vec![output(0, 0, 0), off]] {
        let found = targets((1200, 820), &outputs, DisplayPages::default());
        assert!(!found
            .iter()
            .any(|(id, _)| id.starts_with("display-select-") || id.starts_with("display-side-")));
        assert!(area(&found, "display-scale-0").is_some());
    }
}
