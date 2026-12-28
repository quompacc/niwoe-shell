use super::*;

fn all() -> Buttons {
    Buttons {
        minimize: true,
        fill: true,
        ..Buttons::default()
    }
}

#[test]
fn the_parts_stay_in_the_window_and_apart() {
    for (w, h) in [
        (M.width, M.height),
        (M.min_width, M.min_height),
        (2560, 1400),
    ] {
        for (list, details, searching) in [
            (false, false, false),
            (true, true, true),
            (false, true, false),
        ] {
            let l = Layout::new(w, h, list, details, searching, Part::Whole, all());
            assert!(l.path.w > 60.0 && l.path.x > l.side.right(), "{w}");
            assert!(l.path.right() <= l.search.x);
            assert!(l.search.right() < l.buttons[0].x);
            assert!(l.buttons[3].right() <= l.frame.start(w) as f32);
            assert!(l.files.w >= M.name_min as f32 && l.files.x >= l.side.right());
            assert!(l.scrollbar().right() <= w as f32);
            if l.details.w > 0.0 {
                assert!(l.files.right() < l.details.x);
                assert!(l.details.right() < w as f32);
            }
        }
    }
}

#[test]
fn a_grid_finds_its_items_and_shows_the_last_one() {
    let area = Rect::new(228.0, 52.0, 960.0, 600.0);
    let g = Grid::tiles(area, 1, 43);
    assert_eq!(g.columns, 5);
    let r = g.rect(7, 0.0);
    let inside = (f64::from(r.x) + 5.0, f64::from(r.y) + 5.0);
    assert_eq!(g.at(inside.0, inside.1, 0.0), Some(7));
    let scroll = g.reveal(42, 0.0);
    assert!(scroll > 0.0 && scroll <= g.most());
    assert!(g.rect(42, scroll).bottom() <= area.bottom());
    assert!(g.visible(scroll).contains(&42));
    assert_eq!(g.reveal(0, scroll), 0.0);
    assert_eq!(Grid::tiles(area, 1, 0).visible(0.0), 0..0);
}

#[test]
fn the_keys_move_by_items_and_rows() {
    let g = Grid::tiles(Rect::new(0.0, 0.0, 960.0, 600.0), 1, 13);
    assert_eq!(g.moved(None, 1, false), Some(0));
    assert_eq!(g.moved(Some(3), 1, true), Some(8));
    assert_eq!(g.moved(Some(3), -1, true), Some(3));
    assert_eq!(g.moved(Some(8), 1, true), Some(12));
    assert_eq!(g.moved(Some(0), -1, false), Some(0));
    assert_eq!(Grid::default().moved(None, 1, false), None);
}

#[test]
fn a_frame_touches_the_items_under_it() {
    let g = Grid::tiles(Rect::new(0.0, 0.0, 960.0, 600.0), 1, 13);
    let r = g.rect(6, 0.0);
    let hit: Vec<usize> = (0..13)
        .filter(|&i| g.touches(i, (r.right() + 20.0, r.y + 9.0), (r.x + 9.0, r.y + 4.0)))
        .collect();
    assert_eq!(hit, [6, 7]);
}

#[test]
fn a_narrow_list_gives_up_the_date_first() {
    assert!(Columns::new(900.0).date.is_some());
    // What the smallest window leaves for it.
    let narrow = Columns::new((M.min_width - M.side - 2 * M.pad) as f32);
    assert!(narrow.date.is_none() && narrow.name_w > 150.0);
}

#[test]
fn the_places_come_in_groups_with_the_recent_files_below_home() {
    let place = |kind| Place {
        kind,
        label: "x".into(),
        path: "/x".into(),
        note: String::new(),
    };
    let places = [place(Kind::Home), place(Kind::Share), place(Kind::Device)];
    let rows = rows(&places);
    let what: Vec<String> = rows
        .iter()
        .map(|r| match r {
            Row::Trash(_) => "trash".into(),
            Row::Browse(_) => "browse".into(),
            Row::Caption(label, _) => (*label).to_owned(),
            Row::Place(i, _) => i.to_string(),
            Row::Recent(_) => "recent".into(),
        })
        .collect();
    assert_eq!(
        what,
        ["ORTE", "0", "recent", "trash", "GERÄTE", "2", "NETZ", "1", "browse"]
    );
    assert!(rows
        .windows(2)
        .all(|w| w[0].rect().bottom() <= w[1].rect().y));
}
