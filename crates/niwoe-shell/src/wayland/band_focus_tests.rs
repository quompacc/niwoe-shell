//! What must come to an end: the rules and the focus of an open menu.

use super::tests::{band, Niri};
use super::*;

/// Two workspaces and their second parts, all in place.
fn two() -> (Niri, Band) {
    let (mut niri, mut band) = (Niri::new(&["Web", "Code"]), band());
    niri.settle(&mut band);
    (niri, band)
}

#[test]
fn a_next_monitor_nobody_switched_follows_the_main_one() {
    let (mut niri, mut band) = two();
    // niri shows another part there, the focus is on the main monitor.
    let part = niri.now.part_of(2).unwrap().id;
    niri.show(part);
    niri.show(1);
    niri.settle(&mut band);
    assert_eq!(niri.now.shown_on("A").unwrap().id, 1);
    assert_eq!(continues(niri.now.shown_on("B").unwrap()), Some(1));
}

#[test]
fn a_next_monitor_switched_by_a_key_takes_the_main_one_along() {
    let (mut niri, mut band) = two();
    let part = niri.now.part_of(2).unwrap().id;
    niri.show(part);
    niri.settle(&mut band);
    assert_eq!(niri.now.shown_on("A").unwrap().id, 2);
    assert!(niri.now.shown_on("B").unwrap().is_focused);
}

#[test]
fn an_open_menu_does_not_undo_a_step() {
    let (mut niri, mut band) = two();
    let part = niri.now.part_of(2).unwrap().id;
    niri.show(part);
    // As at a login: the menu wants the keys on the main monitor.
    for _ in 0..10 {
        let Some(step) = band.step(&niri.now) else {
            assert_eq!(niri.now.shown_on("A").unwrap().id, 2);
            return;
        };
        step.into_iter().for_each(|action| niri.run(action));
        let main = shown_on(&niri.now.workspaces, "A").unwrap().id;
        niri.show(main);
    }
    panic!("the menu and the rules undo each other");
}
