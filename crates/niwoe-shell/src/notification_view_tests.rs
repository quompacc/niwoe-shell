use std::time::{Duration, Instant};

use super::*;
use crate::notifications::state::Urgency;

fn note(id: u32, body: &str, now: Instant) -> Notification {
    Notification {
        created_at: now,
        ..Notification::new(
            id,
            "Aktualisierungen",
            &format!("Meldung {id}"),
            body,
            Some(Duration::from_secs(6)),
        )
    }
}

fn render(
    center: &NotificationCenter,
    history: bool,
    now: Instant,
) -> (tiny_skia::Pixmap, Cards, Vec<(crate::Rect, NoteHit)>) {
    let mut pixmap = tiny_skia::Pixmap::new(T.width as u32, T.surface_height() as u32).unwrap();
    let mut hits = Vec::new();
    let cards = draw(
        &mut pixmap.as_mut(),
        center,
        history,
        None,
        now,
        &ThemeConfig::default(),
        &mut hits,
    );
    if let Ok(dir) = std::env::var("NIWOE_NOTE_PREVIEW") {
        let name = if history { "history" } else { "toasts" };
        pixmap.save_png(format!("{dir}/{name}.png")).unwrap();
    }
    (pixmap, cards, hits)
}

#[test]
fn the_newest_toast_is_full_older_ones_compact_below() {
    let now = Instant::now();
    let mut center = NotificationCenter::default();
    for id in 1..=4 {
        center.push(note(id, "mesa, niri und ein weiteres Paket.", now));
    }
    let (pixmap, cards, hits) = render(&center, false, now);
    assert_eq!(
        cards.len,
        1 + T.max_compact,
        "at most two older toasts show"
    );
    let rects: Vec<_> = cards.iter().copied().collect();
    assert!(rects[0].h > rects[1].h);
    assert_eq!(rects[1].h, T.compact_height);
    assert!(rects
        .windows(2)
        .all(|w| w[0].y + w[0].h + T.row_gap == w[1].y));
    // The newest toast's close button dismisses it; its body opens the list.
    let close = hits
        .iter()
        .find(|(_, h)| *h == NoteHit::Dismiss(4))
        .unwrap()
        .0;
    assert_eq!(
        hit(&hits, f64::from(close.x + 2), f64::from(close.y + 2)),
        Some(NoteHit::Dismiss(4))
    );
    assert_eq!(hit(&hits, 20.0, 20.0), Some(NoteHit::Open));
    let below = rects[2].y + rects[2].h + 4;
    assert_eq!(hit(&hits, 20.0, f64::from(below)), None);
    // Outside the cards the surface stays clear.
    assert_eq!(pixmap.pixel(10, below as u32).unwrap().alpha(), 0);
}

#[test]
fn a_critical_toast_has_no_remaining_time_bar() {
    let now = Instant::now();
    let mut center = NotificationCenter::default();
    center.push(note(1, "", now));
    let timed = render(&center, false, now).1.rects[0].h;
    center.push(Notification {
        urgency: Urgency::Critical,
        ..note(2, "", now)
    });
    let (_, cards, _) = render(&center, false, now);
    assert_eq!(timed - cards.rects[0].h, T.row_gap + T.progress_height);
}

#[test]
fn the_history_lists_entries_with_dnd_and_clear_all() {
    let now = Instant::now();
    let mut center = NotificationCenter::default();
    for id in 1..=3 {
        center.push(note(
            id,
            "Kurz.",
            now - Duration::from_secs(u64::from(id) * 120),
        ));
    }
    let (_, cards, hits) = render(&center, true, now);
    assert_eq!(cards.len, 1);
    for wanted in [
        NoteHit::ToggleDnd,
        NoteHit::ClearAll,
        NoteHit::Remove(1),
        NoteHit::Remove(3),
    ] {
        assert!(hits.iter().any(|(_, h)| *h == wanted), "{wanted:?}");
    }
    assert!(cards.rects[0].h <= T.history_max_height);
    // Newest first.
    let y_of = |id| {
        hits.iter()
            .find(|(_, h)| *h == NoteHit::Remove(id))
            .unwrap()
            .0
            .y
    };
    assert!(y_of(3) < y_of(1));
}

#[test]
fn a_long_history_is_cut_to_the_card_and_an_empty_one_says_so() {
    let now = Instant::now();
    let mut center = NotificationCenter::default();
    let (_, cards, hits) = render(&center, true, now);
    assert!(hits.iter().all(|(_, h)| *h != NoteHit::ClearAll));
    assert!(cards.rects[0].h > 0);
    for id in 1..=30 {
        center.push(note(id, "", now));
    }
    let (_, cards, hits) = render(&center, true, now);
    assert!(cards.rects[0].h <= T.history_max_height);
    assert!(hits
        .iter()
        .all(|(r, _)| r.y + r.h <= cards.rects[0].y + cards.rects[0].h));
}

#[test]
fn body_text_wraps_onto_two_lines_at_words() {
    let (first, second) = wrap_two("eins zwei drei vier fünf sechs sieben acht", 80, META);
    assert!(!first.is_empty() && !second.is_empty());
    assert!(measure_text(&first, META).0 <= 80);
    assert!(!first.ends_with(' '));
    assert_eq!(wrap_two("kurz", 200, META), ("kurz".into(), String::new()));
}

#[test]
fn relative_times_read_naturally() {
    let now = Instant::now() + Duration::from_secs(100_000);
    assert_eq!(relative_time(now, now), "jetzt");
    assert_eq!(
        relative_time(now - Duration::from_secs(150), now),
        "vor 2 Min."
    );
    assert_eq!(
        relative_time(now - Duration::from_secs(7_300), now),
        "vor 2 Std."
    );
    assert_eq!(
        relative_time(now - Duration::from_secs(90_000), now),
        "vor 1 Tg."
    );
}

fn with_parts(id: u32, now: Instant) -> Notification {
    use crate::notifications::state::Action;
    let pixels = vec![120u8; 800 * 450 * 3];
    let preview = crate::notifications::preview::from_raw(800, 450, 2400, false, 8, 3, &pixels);
    Notification {
        actions: vec![
            Action {
                key: "open".into(),
                label: "Öffnen".into(),
            },
            Action {
                key: "folder".into(),
                label: "Ordner zeigen".into(),
            },
        ],
        image: preview.map(std::sync::Arc::new),
        ..note(
            id,
            "In die Zwischenablage kopiert\n~/Bilder/Bildschirmfotos/Bildschirmfoto.png",
            now,
        )
    }
}

#[test]
fn a_toast_shows_its_picture_and_buttons() {
    let now = Instant::now();
    let mut center = NotificationCenter::default();
    let mut single = NotificationCenter::default();
    single.push(note(3, "a\nb", now));
    let plain = render(&single, false, now).1;
    center.push(note(1, "Älter.", now));
    center.push(with_parts(2, now));
    let (_, cards, hits) = render(&center, false, now);
    let (picture_w, picture_h) = crate::notifications::preview::box_size();
    assert_eq!(picture_w as i32, T.width - 2 * T.card_padding);
    assert_eq!(
        cards.rects[0].h - plain.rects[0].h,
        picture_h as i32 + T.row_gap + T.row_gap + T.action_height
    );
    let buttons: Vec<_> = hits
        .iter()
        .filter(|(_, h)| matches!(h, NoteHit::Action(2, _)))
        .collect();
    assert_eq!(buttons.len(), 2);
    assert!(buttons[0].0.x + buttons[0].0.w <= buttons[1].0.x);
    let (r, _) = buttons[1];
    assert_eq!(
        hit(&hits, f64::from(r.x + 3), f64::from(r.y + 3)),
        Some(NoteHit::Action(2, 1))
    );
    // Picture, text and buttons fit the toast; the older one still follows.
    assert!(hits
        .iter()
        .filter(|(_, h)| matches!(h, NoteHit::Action(..)))
        .all(|(r, _)| r.y + r.h <= cards.rects[0].y + cards.rects[0].h));
    assert_eq!(cards.len, 2);
}

#[test]
fn the_history_offers_live_buttons_to_the_keyboard() {
    let now = Instant::now();
    let mut center = NotificationCenter::default();
    center.push(note(1, "Ohne Knöpfe.", now));
    center.push(with_parts(2, now));
    center.push(with_parts(3, now));
    center.dismiss(3);
    let mut pixmap = tiny_skia::Pixmap::new(T.width as u32, T.surface_height() as u32).unwrap();
    let mut hits = Vec::new();
    let cards = draw(
        &mut pixmap.as_mut(),
        &center,
        true,
        Some((2, 1)),
        now,
        &ThemeConfig::default(),
        &mut hits,
    );
    if let Ok(dir) = std::env::var("NIWOE_NOTE_PREVIEW") {
        pixmap
            .save_png(format!("{dir}/history-actions.png"))
            .unwrap();
    }
    // Only the open notification keeps its buttons.
    let buttons: Vec<_> = hits
        .iter()
        .filter_map(|(_, h)| match h {
            NoteHit::Action(id, i) => Some((*id, *i)),
            _ => None,
        })
        .collect();
    assert_eq!(buttons, [(2, 0), (2, 1)]);
    assert!(cards.rects[0].h <= T.history_max_height);
    assert_eq!(
        crate::notification_parts::next_focus(&hits, Some((2, 1)), true),
        Some((2, 0))
    );
}

#[test]
fn a_default_action_makes_the_toast_body_act() {
    let now = Instant::now();
    let mut center = NotificationCenter::default();
    center.push(Notification {
        default_action: true,
        ..note(5, "", now)
    });
    let (_, _, hits) = render(&center, false, now);
    assert_eq!(hit(&hits, 20.0, 20.0), Some(NoteHit::Default(5)));
}
