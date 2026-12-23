use super::*;
use crate::wayland::minimize::tests::{model, window, workspace};

const ROOM: (i32, i32) = (1920, 1036);

fn sized(place: Option<(f64, f64)>, tile: (f64, f64)) -> Window {
    let mut window = window(9, 1, place);
    window.layout.tile_size = tile;
    window.layout.window_size = (tile.0 as i32 - 2, tile.1 as i32 - 2);
    window
}

#[test]
fn a_free_window_never_opens_exactly_on_another() {
    let spaces = || vec![workspace(1, 1, None, true), workspace(2, 2, None, false)];
    let at = |x: f64, y: f64| Some((x, y));
    let shift = |windows| cascade(&model(spaces(), windows), 9);
    assert_eq!(shift(vec![window(9, 1, at(50.0, 40.0))]), 0);
    let on = window(9, 1, at(50.0, 40.0));
    assert_eq!(
        shift(vec![window(1, 1, at(50.0, 40.0)), on.clone()]),
        CASCADE
    );
    let second = window(
        2,
        1,
        at(50.0 + f64::from(CASCADE), 40.0 + f64::from(CASCADE)),
    );
    let first = window(1, 1, at(50.0, 40.0));
    assert_eq!(shift(vec![first, second, on.clone()]), 2 * CASCADE);
    assert_eq!(shift(vec![window(1, 2, at(50.0, 40.0)), on]), 0);
}

#[test]
fn only_the_room_above_the_taskbar_counts_as_filled() {
    assert!(fills(&sized(None, (1920.0, 1036.0)), ROOM));
    assert!(!fills(&sized(None, (1920.0, 1080.0)), ROOM), "fullscreen");
    assert!(!fills(&sized(None, (960.0, 1036.0)), ROOM), "half");
}

#[test]
fn the_place_before_filling_the_monitor_is_kept() {
    let mut free = FreeWindows::new();
    let small = sized(Some((300.0, 100.0)), (802.0, 602.0));
    let full = sized(Some((0.0, 0.0)), (1920.0, 1036.0));
    let taken = sized(None, (802.0, 602.0));
    note_leaving(&mut free, &small, &small, ROOM);
    assert!(free.is_empty(), "still free");
    note_leaving(&mut free, &small, &taken, ROOM);
    let back = Some(Place {
        at: (300.0, 100.0),
        size: (800, 600),
    });
    assert_eq!(
        free[&9],
        Free {
            back,
            was_full: false
        }
    );
    // The button a second time: it goes back, the place is not lost.
    note_leaving(&mut free, &full, &taken, ROOM);
    assert_eq!(
        free[&9],
        Free {
            back,
            was_full: true
        }
    );
}
