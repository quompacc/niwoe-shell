//! The page "Appearance": both sides and every colour world can be chosen.
//! `NIWOE_SETTINGS_PREVIEW=dir` saves it in every look as PNG.
use super::*;
use crate::widget_action::{action_for_id, WidgetAction};
use niwoe_tokens::{Look, Palette};

/// The name of the look whose colours `config` has.
pub(super) fn theme_name_of(config: &ThemeConfig) -> String {
    let palette = Palette::from(&config.colors);
    let look = Look::all().find(|look| look.palette() == palette);
    look.map(Look::name).unwrap_or_default()
}

#[test]
fn every_look_can_be_chosen_from_every_other() {
    let dir = std::env::var("NIWOE_SETTINGS_PREVIEW").ok();
    let (width, height) = (1200, 820);
    for look in Look::all() {
        let config = ThemeConfig {
            colors: look.palette().into(),
            ..Default::default()
        };
        let root = super::provider_tests::tree_with(
            width,
            height,
            SettingsCategory::Theme,
            FormView::default(),
            &super::layout_tests::SHIPPED_SHORTCUTS,
            &config,
        );
        let viewport = niwoe_ui::PixelSize { width, height };
        let layout = niwoe_ui::compute_layout(root.as_ref(), viewport).unwrap();
        let targets = crate::widget_traversal::reachable_targets(root.as_ref(), &layout, viewport);
        for id in LOOK_SIDE_IDS.iter().chain(&LOOK_WORLD_IDS) {
            assert!(targets.iter().any(|(target, _)| target == id), "{id}");
        }
        if let Some(dir) = &dir {
            super::about_tests::paint(root.as_ref(), width, height, &config)
                .save_png(format!("{dir}/theme-{}.png", look.name()))
                .unwrap();
        }
    }
    for (world, id) in LOOK_WORLD_IDS.iter().enumerate() {
        assert_eq!(action_for_id(id), Some(WidgetAction::SetWorld(world)));
    }
    let sides = LOOK_SIDE_IDS.map(action_for_id);
    let expected = [false, true].map(|light| Some(WidgetAction::SetLookLight(light)));
    assert_eq!(sides, expected);
}

/// Both sides are in the picture at every scale of a screen.
#[test]
fn a_world_shows_its_light_side_on_sharp_screens_too() {
    let world = &niwoe_tokens::World::ALL[0];
    for steps in [120, 180, 300] {
        let _scale = niwoe_ui::scale::enter(niwoe_ui::scale::Scale::from_steps(steps));
        let picture = world_picture(world).unwrap();
        let right = picture.pixel(picture.width() - 2, picture.height() / 2);
        let right = right.unwrap().demultiply();
        let light = world.light.background;
        let shown = (right.red(), right.green(), right.blue());
        assert_eq!(shown, (light.r, light.g, light.b), "{steps}");
    }
}
