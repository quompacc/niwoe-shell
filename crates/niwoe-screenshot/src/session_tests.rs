use super::*;

fn window(id: u64, x: i32) -> Candidate {
    Candidate {
        id,
        rect: Rect::new(x, 70, 936, 994),
        title: format!("Fenster {id}"),
        app_id: "kitty".into(),
    }
}

fn session() -> Session {
    let windows = Windows::new(vec![window(1, 16), window(2, 968)], Some(2));
    let mut s = Session::new(Target::Area, 1920, 1080, windows);
    s.video_available = true;
    s
}

#[test]
fn letters_switch_target_and_switches() {
    let mut s = session();
    assert_eq!(s.key(Key::Char('s')), Action::Redraw);
    assert_eq!(s.target, Target::Screen);
    assert_eq!(s.key(Key::Char('s')), Action::None);
    s.key(Key::Char('f'));
    assert_eq!(s.target, Target::Window);
    s.key(Key::Char('z'));
    assert!(s.pointer);
    // Sound belongs to videos only.
    assert_eq!(s.key(Key::Char('t')), Action::None);
    assert_eq!(s.key(Key::Escape), Action::Cancel);
}

#[test]
fn the_focused_window_starts_chosen_and_tab_cycles() {
    let mut s = session();
    s.key(Key::Char('f'));
    assert_eq!(s.windows.chosen().map(|c| c.id), Some(2));
    s.key(Key::Tab { back: false });
    assert_eq!(s.windows.chosen().map(|c| c.id), Some(1));
    s.key(Key::Tab { back: true });
    assert_eq!(s.windows.chosen().map(|c| c.id), Some(2));
    assert!(s.windows.hover(100.0, 500.0));
    assert!(!s.windows.hover(100.0, 500.0));
    // Off every window the choice stays.
    assert!(!s.windows.hover(1915.0, 5.0));
    assert_eq!(s.chosen_rect(), Some(Rect::new(16, 70, 936, 994)));
}

#[test]
fn no_window_target_without_windows() {
    let mut s = Session::new(Target::Window, 800, 600, Windows::new(Vec::new(), None));
    assert_eq!(s.target, Target::Area);
    assert_eq!(s.key(Key::Char('f')), Action::None);
}

#[test]
fn a_video_turns_the_chosen_window_into_an_area() {
    let mut s = session();
    s.key(Key::Char('f'));
    assert_eq!(s.key(Key::Char('v')), Action::Redraw);
    assert_eq!((s.kind, s.target), (Kind::Video, Target::Area));
    assert_eq!(s.area.selection, Rect::new(968, 70, 936, 994));
    assert!(!s.offers(Target::Window));
    s.key(Key::Char('t'));
    assert!(s.audio);
    s.key(Key::Char('v'));
    assert_eq!(s.kind, Kind::Photo);
}

#[test]
fn no_video_without_the_recorder() {
    let mut s = session();
    s.video_available = false;
    assert_eq!(s.key(Key::Char('v')), Action::None);
    assert_eq!(s.kind, Kind::Photo);
}

#[test]
fn arrows_work_on_the_area_only() {
    let mut s = session();
    let before = s.area.selection;
    let right = |shift, ctrl| Key::Arrow {
        dx: 1,
        dy: 0,
        shift,
        ctrl,
    };
    s.key(right(false, false));
    assert_eq!(s.area.selection.x, before.x + 1);
    s.key(right(false, true));
    assert_eq!(s.area.selection.x, before.x + 11);
    s.key(right(true, false));
    assert_eq!(s.area.selection.w, before.w + 1);
    s.key(Key::Char('s'));
    assert_eq!(s.key(right(false, false)), Action::None);
    assert_eq!(s.chosen_rect(), Some(Rect::new(0, 0, 1920, 1080)));
    assert_eq!(s.key(Key::Enter), Action::Shoot);
}

#[test]
fn the_switches_work_without_their_letters() {
    let mut s = session();
    assert_eq!(s.toggle_pointer(), Action::Redraw);
    assert!(s.pointer);
    assert_eq!(s.toggle_audio(), Action::None);
    s.set_kind(Kind::Video);
    assert_eq!(s.toggle_audio(), Action::Redraw);
    assert!(s.audio);
}

#[test]
fn the_tool_follows_the_pointer_until_an_area_is_drawn() {
    let mut s = session();
    assert!(s.follows_pointer(), "the first area is nobody's choice");
    s.area.press(20.0, 20.0);
    s.area.motion(300.0, 200.0);
    assert!(!s.follows_pointer());
    s.area.release();
    assert!(!s.follows_pointer(), "a drawn area stays");
    s.set_target(Target::Screen);
    assert!(s.follows_pointer());
    s.set_target(Target::Window);
    assert!(s.follows_pointer());
}

#[test]
fn a_click_that_draws_nothing_does_not_hold_the_tool() {
    let mut s = session();
    s.area.begin(20.0, 20.0);
    s.area.release();
    assert!(s.follows_pointer());
}

#[test]
fn to_share_there_are_only_screens_and_windows() {
    let mut s = Session::new(Target::Window, 800, 600, Windows::default());
    s.share();
    assert_eq!(s.target, Target::Screen);
    assert!(!s.offers(Target::Area) && !s.offers(Target::Window));
    assert_eq!(s.set_kind(Kind::Photo), Action::None);
    assert_eq!(s.toggle_pointer(), Action::None);
    assert_eq!(s.key(Key::Enter), Action::Shoot);
}

#[test]
fn a_photo_can_be_copied_without_a_file() {
    let mut s = Session::new(Target::Area, 800, 600, Windows::default());
    s.video_available = true;
    assert_eq!(s.key(Key::Copy), Action::Copy);
    s.set_kind(Kind::Video);
    assert_eq!(s.key(Key::Copy), Action::None);
    s.set_kind(Kind::Photo);
    s.share();
    assert_eq!(s.copy(), Action::None);
}
