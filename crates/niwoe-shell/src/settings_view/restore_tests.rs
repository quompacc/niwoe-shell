//! The page "Wiederherstellung" in its states.

use super::*;
use crate::updates::restore::Snapshot;
use crate::updates::{Finished, Job, Running, View};

fn view(count: usize) -> View {
    let mut view = View::default();
    view.restore.read = Ok(true);
    view.restore.list = (0..count)
        .map(|i| Snapshot {
            name: format!("niwoe-2026122{i}-122829-update"),
            time: format!("2{i}.12.2026, 13:28"),
        })
        .collect();
    view
}

/// The ids that can be reached, on both canvas sizes; content must fit.
fn ids(view: &View, armed: bool) -> Vec<&'static str> {
    let theme = crate::ui::tokens::theme_from_config(&niwoe_config::ThemeConfig::default());
    let mut found = Vec::new();
    for (width, height) in [(1200u32, 820), (1040, 700)] {
        let width = width - niwoe_tokens::ControlCenter::DEFAULT.sidebar_width as u32;
        let height = page_body_height(height);
        let viewport = niwoe_ui::PixelSize { width, height };
        let root = restore_page(width, height, view, armed, &theme.palette);
        let layout = niwoe_ui::compute_layout(root.as_ref(), viewport).unwrap();
        let card = &layout.root.children[0];
        for row in &card.children[1].children {
            let bottom = card.children[1].rect.y + row.rect.y + row.rect.height;
            assert!(bottom <= card.rect.height, "{bottom} leaves the card");
            assert!(row.rect.width <= card.rect.width);
        }
        found = crate::widget_traversal::focus_targets(root.as_ref(), &layout, viewport)
            .into_iter()
            .map(|(id, _)| id)
            .collect();
    }
    found
}

#[test]
fn every_snapshot_offers_the_return_and_asks_first() {
    let mut v = view(5);
    assert_eq!(ids(&v, false), RESTORE_IDS[..5]);
    ids(&view(8), false);
    v.restore.chosen = Some(v.restore.list[1].clone());
    assert_eq!(ids(&v, false), ["restore-go", "restore-no"]);
    for id in RESTORE_IDS.iter().chain(&["restore-go", "restore-no"]) {
        assert!(crate::widget_action::action_for_id(id).is_some(), "{id}");
    }
}

#[test]
fn nothing_can_be_chosen_while_it_runs_or_before_the_restart() {
    let mut v = view(5);
    v.running = Some(Running {
        job: Job::Rollback("x".into()),
        ..Running::default()
    });
    assert!(ids(&v, false).is_empty());
    v.running = None;
    v.restore.aside = true;
    v.restore.chosen = Some(v.restore.list[0].clone());
    assert_eq!(ids(&v, false), ["power-restart"]);
    assert_eq!(ids(&v, true), ["power-restart"]);
}

#[test]
fn a_failure_keeps_the_list_and_an_empty_one_says_so() {
    let mut v = view(5);
    v.finished = Some(Finished {
        job: Job::Rollback("x".into()),
        code: "rollback-failed".into(),
        ..Finished::default()
    });
    assert_eq!(ids(&v, false), RESTORE_IDS[..5]);
    assert!(ids(&view(0), false).is_empty());
    assert!(ids(&View::default(), false).is_empty());
}
