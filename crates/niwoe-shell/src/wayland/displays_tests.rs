use super::*;

fn side(name: &str) -> Side {
    Side {
        name: name.into(),
        width: 2560.0,
        height: 1440.0,
    }
}

fn two(chosen: Option<&str>, display_use: DisplayUse) -> Sides {
    let all = vec![((2560, 0), side("R")), ((0, 0), side("L"))];
    sides_of(all, chosen, display_use).unwrap()
}

#[test]
fn the_leftmost_monitor_is_the_main_one_until_another_is_chosen() {
    let names = |chosen| {
        let sides = two(chosen, DisplayUse::Extend);
        (sides.main.name, sides.next.name)
    };
    assert_eq!(names(None), ("L".into(), "R".into()));
    assert_eq!(names(Some("R")), ("R".into(), "L".into()));
    assert_eq!(names(Some("gone")), ("L".into(), "R".into()));
    let one = vec![((0, 0), side("L"))];
    assert_eq!(sides_of(one, None, DisplayUse::Mirror), None);
}

#[test]
fn niri_is_told_only_what_this_use_needs() {
    let mut entry = niwoe_config::OutputEntry::defaults_for("R");
    entry.position = niwoe_config::OutputPositionConfig::Coord { x: 2560, y: 0 };
    let entries = [entry];
    let alone = kdl(&entries, None, true);
    assert!(!alone.contains("window-rule") && alone.contains("x=2560"));
    let extended = kdl(&entries, Some(&two(None, DisplayUse::Extend)), true);
    assert!(extended.contains("open-focused false") && extended.contains("x=2560"));
    // Free windows do not go over: niri gives them the focus itself.
    let free = kdl(&entries, Some(&two(None, DisplayUse::Extend)), false);
    assert_eq!(free, alone);
}

#[test]
fn a_mirrored_monitor_stands_far_off_and_shows_only_the_picture() {
    let mirrored = two(None, DisplayUse::Mirror);
    assert_eq!(mirrored.mirrors, ["R"]);
    for entries in [vec![], vec![niwoe_config::OutputEntry::defaults_for("R")]] {
        let kdl = kdl(&entries, Some(&mirrored), true);
        assert_eq!(kdl.matches("output \"R\" {").count(), 1, "{kdl}");
        assert!(kdl.contains("position x=100000 y=0"), "{kdl}");
        assert!(kdl.contains("open-on-output \"R\""), "{kdl}");
        assert!(
            kdl.contains("output \"L\" {\n    position x=0 y=0"),
            "{kdl}"
        );
    }
    assert!(is_away(AWAY) && !is_away(7680));
}

#[test]
fn a_name_in_a_rule_matches_only_itself() {
    assert_eq!(exactly("at.yrlf.wl_mirror"), r"at\.yrlf\.wl_mirror");
    assert_eq!(exactly("niwoe-mirror HDMI-A-1"), "niwoe-mirror HDMI-A-1");
}
