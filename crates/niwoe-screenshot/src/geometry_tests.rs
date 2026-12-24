use super::*;

fn area() -> Area {
    let mut a = Area::new(1920, 1080);
    a.select(Rect::new(520, 214, 800, 450));
    a
}

#[test]
fn the_first_selection_is_centred() {
    let a = Area::new(1000, 500);
    assert_eq!(a.selection, Rect::new(300, 150, 400, 200));
}

#[test]
fn dragging_outside_draws_a_new_selection_in_any_direction() {
    let mut a = area();
    assert_eq!(a.grip_at(100.0, 100.0), Grip::New);
    a.press(300.0, 300.0);
    assert!(a.motion(100.0, 120.0));
    a.release();
    assert_eq!(a.selection, Rect::new(100, 120, 200, 180));
}

#[test]
fn a_click_keeps_the_old_selection() {
    let mut a = area();
    a.press(100.0, 100.0);
    a.motion(103.0, 102.0);
    a.release();
    assert_eq!(a.selection, Rect::new(520, 214, 800, 450));
}

#[test]
fn dragging_inside_moves_and_stays_on_the_screen() {
    let mut a = area();
    assert_eq!(a.grip_at(900.0, 400.0), Grip::Move);
    a.press(900.0, 400.0);
    a.motion(910.0, 395.0);
    assert_eq!(a.selection, Rect::new(530, 209, 800, 450));
    a.motion(5000.0, -5000.0);
    a.release();
    assert_eq!(a.selection, Rect::new(1120, 0, 800, 450));
}

#[test]
fn handles_pull_their_edges_and_flip_past_the_other_side() {
    let mut a = area();
    assert_eq!(a.grip_at(1320.0, 664.0), Grip::Resize(Handle::BottomRight));
    a.press(1320.0, 664.0);
    a.motion(1400.0, 700.0);
    a.release();
    assert_eq!(a.selection, Rect::new(520, 214, 880, 486));

    assert_eq!(a.grip_at(520.0, 457.0), Grip::Resize(Handle::Left));
    a.press(520.0, 457.0);
    a.motion(1500.0, 300.0);
    a.release();
    // The left edge went past the right one: the sides swapped, height kept.
    assert_eq!(a.selection, Rect::new(1400, 214, 100, 486));
}

#[test]
fn keys_move_and_resize_inside_the_screen() {
    let mut a = area();
    a.nudge(-10, 0);
    assert_eq!(a.selection.x, 510);
    a.nudge(-1000, 0);
    assert_eq!(a.selection.x, 0);
    a.grow(10, -5);
    assert_eq!((a.selection.w, a.selection.h), (810, 445));
    a.grow(-5000, 0);
    assert_eq!(a.selection.w, 1);
    a.grow(5000, 5000);
    assert_eq!(a.selection, Rect::new(0, 214, 1920, 866));
}

#[test]
fn rectangles_scale_to_physical_pixels() {
    let r = Rect::new(10, 20, 30, 40);
    assert_eq!(r.scaled(2.0), Rect::new(20, 40, 60, 80));
    assert_eq!(r.scaled(1.25), Rect::new(13, 25, 37, 50));
    assert!(Rect::new(0, 0, 5, 5)
        .intersect(Rect::new(6, 6, 2, 2))
        .is_empty());
}

#[test]
fn a_press_on_another_screen_starts_a_new_area_even_in_the_middle() {
    let mut a = Area::new(1000, 800);
    let first = a.selection;
    a.begin(500.0, 400.0);
    assert!(a.motion(700.0, 500.0));
    a.release();
    assert_eq!(a.selection, Rect::new(500, 400, 200, 100));
    // A mere click gives the screen its usual first selection.
    let mut b = Area::new(1000, 800);
    b.begin(500.0, 400.0);
    b.release();
    assert_eq!(b.selection, first);
}
