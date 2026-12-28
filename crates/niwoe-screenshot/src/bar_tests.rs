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
    let narrow = layout(&s, 800, 600, &measure);
    assert_eq!((wide.room, narrow.room), (Room::Wide, Room::Compact));
    let upright = layout(&s, 640, 1280, &measure);
    assert_eq!(upright.room, Room::Tight);
    assert!(upright.rect.w <= 640, "{}", upright.rect.w);
    assert!(narrow.rect.w < wide.rect.w);
    assert!(narrow.rect.w <= 800);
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
fn all_buttons_are_equally_high_and_lie_on_a_ground() {
    for room in [1920, 800, 640] {
        let bar = layout(&session(true), room, 1080, &measure);
        for p in &bar.parts {
            assert_eq!(
                (p.rect.y, p.rect.h),
                (bar.rect.y + T.bar_padding, T.button_height)
            );
        }
    }
}

#[test]
fn a_button_says_its_key_above_the_bar() {
    let s = session(true);
    let bar = layout(&s, 1920, 1080, &measure);
    for b in buttons(&bar) {
        let tip = bar.tip_rect(b, s.kind, &measure).unwrap();
        assert_eq!(tip.bottom(), bar.rect.y - T.hint_gap);
        assert!(tip.x >= bar.rect.x && tip.right() <= bar.rect.right());
    }
    // Nothing else is explained for a photo
    assert_eq!(hint(&s), None);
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
