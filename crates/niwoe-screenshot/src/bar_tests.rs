use super::*;
use crate::session::{Candidate, Windows};

/// Seven pixels per character, like a narrow UI face.
fn measure(text: &str, _size: f32) -> i32 {
    text.chars().count() as i32 * 7
}

fn session(video: bool) -> Session {
    let windows = Windows::new(
        vec![Candidate {
            id: 1,
            rect: Rect::new(0, 0, 100, 100),
            title: "a".into(),
            app_id: "b".into(),
        }],
        None,
    );
    let mut s = Session::new(Target::Area, 1920, 1080, windows);
    s.video_available = video;
    s
}

fn buttons(bar: &Bar) -> Vec<Button> {
    bar.parts
        .iter()
        .filter_map(|p| match p.part {
            Part::Button(b) => Some(b),
            _ => None,
        })
        .collect()
}

#[test]
fn the_bar_sits_centred_at_the_bottom_and_parts_do_not_overlap() {
    let bar = layout(&session(true), 1920, 1080, &measure);
    assert_eq!(bar.rect.bottom(), 1080 - T.bar_bottom);
    assert_eq!(bar.rect.h, T.bar_height);
    assert!((bar.rect.x - (1920 - bar.rect.right())).abs() <= 1);
    let mut last_right = bar.rect.x;
    for p in bar.parts.iter().filter(|p| !matches!(p.part, Part::Group)) {
        assert!(p.rect.x >= last_right, "{p:?}");
        assert!(p.rect.y >= bar.rect.y && p.rect.bottom() <= bar.rect.bottom());
        last_right = p.rect.right();
    }
    assert!(last_right <= bar.rect.right());
}

#[test]
fn video_parts_only_when_the_recorder_is_there() {
    let photo_only = buttons(&layout(&session(false), 1920, 1080, &measure));
    assert!(!photo_only.contains(&Button::Kind(Kind::Video)));
    assert!(!photo_only.contains(&Button::Sound));
    let mut s = session(true);
    let with_video = buttons(&layout(&s, 1920, 1080, &measure));
    assert!(with_video.contains(&Button::Kind(Kind::Video)));
    assert!(!with_video.contains(&Button::Sound));
    s.key(crate::session::Key::Char('v'));
    let recording = buttons(&layout(&s, 1920, 1080, &measure));
    assert!(recording.contains(&Button::Sound));
    // No window target for a video.
    assert!(!recording.contains(&Button::Target(Target::Window)));
}

#[test]
fn narrow_screens_drop_the_segment_labels() {
    let s = session(true);
    let wide = layout(&s, 1920, 1080, &measure);
    let narrow = layout(&s, 1366, 768, &measure);
    assert_eq!((wide.room, narrow.room), (Room::Wide, Room::Compact));
    let upright = layout(&s, 720, 1280, &measure);
    assert_eq!(upright.room, Room::Tight);
    assert!(upright.rect.w <= 720, "{}", upright.rect.w);
    assert!(narrow.rect.w < wide.rect.w);
    assert!(narrow.rect.w <= 1366);
}

#[test]
fn clicks_find_their_button() {
    let bar = layout(&session(true), 1920, 1080, &measure);
    for p in &bar.parts {
        if let Part::Button(b) = p.part {
            let (x, y) = (p.rect.x + p.rect.w / 2, p.rect.y + p.rect.h / 2);
            assert_eq!(bar.hit(f64::from(x), f64::from(y)), Some(b));
        }
    }
    assert_eq!(bar.hit(5.0, 5.0), None);
}

#[test]
fn the_hint_sits_above_the_bar() {
    let s = session(false);
    let bar = layout(&s, 1920, 1080, &measure);
    let (items, _) = hints(&s);
    let hint = hint_rect(&bar, items, None, &measure);
    assert_eq!(hint.bottom(), bar.rect.y - T.hint_gap);
    assert!(hint.w > 0 && hint.x > 0);
}

#[test]
fn only_a_photo_can_be_copied() {
    let mut s = session(true);
    let copies = |s: &Session| buttons(&layout(s, 1920, 1080, &measure)).contains(&Button::Copy);
    assert!(copies(&s));
    s.key(crate::session::Key::Char('v'));
    assert!(!copies(&s));
    s.share();
    assert!(!copies(&s));
}
