use super::*;

fn apps(names: &[&str]) -> Vec<DesktopApp> {
    let app = |name: &&str| DesktopApp::new(name.to_string(), vec![name.to_lowercase()], false);
    names.iter().map(app).collect()
}

#[test]
fn programs_are_filed_by_letter_with_umlauts_at_their_base() {
    let all = apps(&["Zip", "Ärger", "Anki", "0 A.D.", "browser", "Hidden", "Aal"]);
    let (order, lines) = list(&all, |program| program == "hidden");
    let names: Vec<&str> = order.iter().map(|&i| all[i].name.as_str()).collect();
    assert_eq!(names, ["0 A.D.", "Aal", "Anki", "Ärger", "browser", "Zip"]);
    let letters: String = lines
        .iter()
        .filter_map(|line| match line {
            Line::Letter(letter) => Some(*letter),
            Line::App(_) => None,
        })
        .collect();
    assert_eq!(letters, "#ABZ");
    assert_eq!(lines[1], Line::App(0));
    assert_eq!(list(&[], |_| false), (vec![], vec![]));
}

#[test]
fn the_list_scrolls_no_further_than_its_end() {
    let names: Vec<String> = (0..30).map(|n| format!("App {n:02}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let (_, lines) = list(&apps(&names), |_| false);
    let height = 5 * S.row_height;
    assert_eq!(last_scroll(&lines, height), lines.len() - 5);
    assert_eq!(last_scroll(&lines, 100_000), 0);
    assert_eq!(last_scroll(&[], height), 0);
    // The program selected is always inside, whichever way it was reached.
    let mut scroll = 0;
    for app in (0..30).chain((0..30).rev()) {
        scroll = scroll_to(&lines, scroll, app, height);
        let at = lines.iter().position(|l| *l == Line::App(app)).unwrap();
        let span: i32 = lines[scroll..=at].iter().map(|l| l.height()).sum();
        assert!(span <= height, "program {app}");
    }
    assert_eq!(scroll, 0, "the first one brings its letter");
}

#[test]
fn every_stop_is_reached_by_keyboard_and_opens_something() {
    let order = Order {
        apps: 5,
        tiles: 6,
        recent: 2,
    };
    let steps = [
        Step::Up,
        Step::Down,
        Step::Left,
        Step::Right,
        Step::NextPart,
        Step::PreviousPart,
    ];
    let mut reached = std::collections::BTreeSet::from([order.step(None, Step::Down, 0)]);
    loop {
        let next: Vec<usize> = reached
            .iter()
            .flat_map(|&at| steps.map(|step| order.step(Some(at), step, 2)))
            .collect();
        let before = reached.len();
        reached.extend(next);
        if reached.len() == before {
            break;
        }
    }
    assert!(reached.iter().copied().eq(0..order.len()));
    assert!((0..order.len()).all(|index| order.stop(index).is_some()));
    assert_eq!(order.stop(order.len()), None);
}

#[test]
fn an_empty_menu_can_be_walked_too() {
    let order = Order {
        apps: 0,
        tiles: 0,
        recent: 0,
    };
    let all = [
        Step::Up,
        Step::Down,
        Step::Left,
        Step::Right,
        Step::PageUp,
        Step::PageDown,
        Step::Home,
        Step::End,
        Step::NextPart,
        Step::PreviousPart,
    ];
    for now in std::iter::once(None).chain((0..order.len()).map(Some)) {
        for step in all {
            assert!(order.step(now, step, 0) < order.len());
        }
    }
}

#[test]
fn arrows_go_the_way_they_point() {
    let order = Order {
        apps: 5,
        tiles: 6,
        recent: 2,
    };
    let go = |from: usize, step| order.step(Some(from), step, 3);
    assert_eq!(go(1, Step::Right), order.tile(0));
    assert_eq!(go(order.tile(0), Step::Left), 3);
    assert_eq!(go(order.tile(1), Step::Down), order.tile(5));
    assert_eq!(go(order.tile(3), Step::Down), order.tile(5));
    assert_eq!(go(order.tile(5), Step::Down), order.recent(0));
    assert_eq!(go(order.recent(1), Step::Down), order.store());
    assert_eq!(go(order.store(), Step::Down), order.session(0));
    assert_eq!(go(order.session(2), Step::Up), order.store());
    assert_eq!(go(order.recent(0), Step::Up), order.tile(5));
}
