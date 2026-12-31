//! The page "Time and weather": what can be clicked, on both sizes and in every
//! language. `NIWOE_SETTINGS_PREVIEW=dir` saves it, dark and light.
use super::*;
use crate::clock_settings::{tests::sample, ClockState, Edit, Network, Search, SystemClock};

fn ids(name: &str, system: SystemClock, edit: Option<&Edit>) -> Vec<&'static str> {
    let dir = std::env::var("NIWOE_SETTINGS_PREVIEW").ok();
    let state = ClockState::Ready(Box::new(system));
    let mut found: Vec<Vec<&'static str>> = Vec::new();
    for language in niwoe_i18n::Language::ALL {
        niwoe_i18n::with_language(language, || {
            for (mode, config) in [
                ("dark", ThemeConfig::default()),
                ("light", super::shortcut_tests::light()),
            ] {
                for (width, height) in [(1200, 820), (1040, 700)] {
                    let root = super::provider_tests::tree_with_state(
                        (width, height),
                        SettingsCategory::Clock,
                        FormView::default(),
                        &super::layout_tests::SHIPPED_SHORTCUTS,
                        &config,
                        (&Default::default(), None),
                        (&state, edit),
                    );
                    let viewport = niwoe_ui::PixelSize { width, height };
                    let layout = niwoe_ui::compute_layout(root.as_ref(), viewport).unwrap();
                    let targets = crate::widget_traversal::reachable_targets(
                        root.as_ref(),
                        &layout,
                        viewport,
                    );
                    let own = targets.iter().map(|(id, _)| *id);
                    found.push(own.filter(|id| id.starts_with("clock-")).collect());
                    if let Some(dir) = &dir {
                        let language = language.code();
                        super::about_tests::paint(root.as_ref(), width, height, &config)
                            .save_png(format!("{dir}/clock-{name}-{language}-{mode}-{width}.png"))
                            .unwrap();
                    }
                }
            }
        });
    }
    assert!(found.windows(2).all(|pair| pair[0] == pair[1]), "{found:?}");
    found.remove(0)
}

#[test]
fn the_time_can_be_set_only_when_the_network_does_not() {
    let on = ids("network", sample(Network::On { agreed: true }), None);
    assert!(on.contains(&"clock-edit-zone") && !on.contains(&"clock-edit-time"));
    let off = ids("by-hand", sample(Network::Off), None);
    assert!(off.contains(&"clock-edit-zone") && off.contains(&"clock-edit-time"));
    let none = SystemClock {
        fixed_zone: true,
        failed: true,
        ..sample(Network::Missing)
    };
    let none = ids("missing", none, None);
    assert!(!none
        .iter()
        .any(|id| id.starts_with("clock-network") || *id == "clock-edit-zone"));
    assert!(none.contains(&"clock-edit-time") && none.contains(&"clock-hours-12"));
}

#[test]
fn zones_found_can_be_taken_but_not_the_one_in_use() {
    let system = sample(Network::Off);
    let mut edit = Edit::zone();
    "germany".chars().for_each(|c| edit.push(&system.zones, c));
    let found = ids("zone", system.clone(), Some(&edit));
    assert!(!found.contains(&"clock-found-0") && found.contains(&"clock-found-1"));
    let mut edit = Edit::time();
    edit.push(&[], 'x');
    assert!(edit.change(&[]).is_none());
    let typing = ids("time", system, Some(&edit));
    assert!(typing.contains(&"clock-save") && typing.contains(&"clock-cancel"));
}

#[test]
fn a_place_is_searched_and_one_found_is_taken() {
    let place = |name: &str, north| crate::weather::Found {
        place: niwoe_config::WeatherPlace::new(name, north, 999).unwrap(),
        region: "Deutschland".into(),
    };
    let edit = |search| Edit::Place {
        typed: "Hamb".into(),
        search,
    };
    let on = Network::On { agreed: true };
    let rest = ids("network", sample(on), None);
    assert!(rest.contains(&"clock-weather-off") && rest.contains(&"clock-edit-place"));
    let typing = ids("place", sample(on), Some(&edit(Search::Typing)));
    assert!(typing.contains(&"clock-save") && !typing.contains(&"clock-edit-place"));
    // The first one is in use.
    let found = Search::Found(vec![place("Hamburg", 5355), place("Hambach", 4933)]);
    let found = ids("place-found", sample(on), Some(&edit(found)));
    assert!(!found.contains(&"clock-found-0") && found.contains(&"clock-found-1"));
}
