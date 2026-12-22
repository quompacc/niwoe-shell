use super::*;

fn place(x: i32, y: i32, width: i32, height: i32) -> Place {
    Place {
        x,
        y,
        width,
        height,
    }
}

fn two_4k() -> Vec<Place> {
    vec![place(0, 0, 2560, 1440), place(2560, 0, 2560, 1440)]
}

fn corners(places: &[Place]) -> Vec<(i32, i32)> {
    places.iter().map(|p| (p.x, p.y)).collect()
}

#[test]
fn two_equal_monitors_take_every_side() {
    for (side, expected) in [
        (Side::Left, [(0, 0), (2560, 0)]),
        (Side::Right, [(2560, 0), (0, 0)]),
        (Side::Above, [(0, 0), (0, 1440)]),
        (Side::Below, [(0, 1440), (0, 0)]),
    ] {
        let new = beside(&two_4k(), 0, side);
        assert_eq!(corners(&new), expected, "{side:?}");
        assert_eq!(side_of(&new, 0), Some(side));
    }
}

#[test]
fn a_smaller_monitor_is_centred() {
    let places = [place(0, 0, 2560, 1440), place(2560, 0, 1920, 1080)];
    assert_eq!(
        corners(&beside(&places, 1, Side::Left)),
        [(1920, 0), (0, 180)]
    );
    assert_eq!(
        corners(&beside(&places, 1, Side::Below)),
        [(0, 0), (320, 1440)]
    );
}

#[test]
fn a_new_size_leaves_no_gap_and_no_overlap() {
    for (width, height) in [(1920, 1080), (3840, 2160), (2195, 1235), (1440, 2560)] {
        let new = resized(&two_4k(), 0, width, height);
        assert_eq!(corners(&new), [(0, 0), (width, 0)]);
        let stacked = beside(&two_4k(), 0, Side::Above);
        let new = resized(&stacked, 0, width, height);
        assert_eq!(corners(&new), [(0, 0), (0, height)]);
    }
}

#[test]
fn a_dragged_monitor_goes_to_the_nearest_side_and_snaps() {
    let places = two_4k();
    // Dropped over the left half of the other one, a little too low.
    assert_eq!(
        corners(&dropped(&places, 0, 4600, 100)),
        [(2560, 0), (0, 0)]
    );
    assert_eq!(
        corners(&dropped(&places, 0, 2500, 1300)),
        [(0, 1440), (0, 0)]
    );
    // Onto the other one: past it, wherever exactly it was let go.
    for (x, y) in [(2560, 0), (1400, 100), (3700, -90)] {
        assert_eq!(
            side_of(&dropped(&places, 0, x, y), 0),
            Some(Side::Right),
            "{x} {y}"
        );
        assert_eq!(
            side_of(&dropped(&places, 1, 2560 - x, y), 1),
            Some(Side::Left),
            "{x} {y}"
        );
    }
    let stacked = beside(&places, 0, Side::Above);
    assert_eq!(
        side_of(&dropped(&stacked, 0, 200, 1400), 0),
        Some(Side::Below)
    );
    // Half offset is kept.
    assert_eq!(
        corners(&dropped(&places, 0, 100, 700)),
        [(0, 700), (2560, 0)]
    );
    // Far away in the corner: still touching.
    assert!(sound(&dropped(&places, 0, 90_000, 90_000)));
}

#[test]
fn three_monitors_close_the_gap_and_reach_every_order() {
    let row = vec![
        place(0, 0, 1920, 1080),
        place(1920, 0, 2560, 1440),
        place(4480, 0, 1280, 1024),
    ];
    let new = beside(&row, 1, Side::Right);
    assert_eq!((new[0].x, new[2].x, new[1].x), (0, 1920, 3200));
    let new = beside(&row, 2, Side::Left);
    assert_eq!((new[2].x, new[0].x, new[1].x), (0, 1280, 3200));
    let new = dropped(&row, 0, 1920, 1300);
    assert_eq!(side_of(&new, 0), Some(Side::Below));
}

#[test]
fn whatever_happens_the_result_is_sound() {
    // A fixed pseudo-random walk over all operations.
    let mut seed = 7u32;
    let mut next = |n: u32| {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (seed >> 16) % n
    };
    for count in 2..5usize {
        let mut places = settled(vec![place(0, 0, 1920, 1080); count]);
        for step in 0..3000 {
            let i = next(count as u32) as usize;
            places = match next(3) {
                0 => resized(&places, i, 800 + next(3000) as i32, 600 + next(3000) as i32),
                1 => beside(&places, i, Side::ALL[next(4) as usize]),
                _ => dropped(
                    &places,
                    i,
                    next(12_000) as i32 - 3000,
                    next(9000) as i32 - 3000,
                ),
            };
            assert!(sound(&places), "step {step}: {places:?}");
            assert_eq!(places.iter().map(|p| p.x).min(), Some(0));
            assert_eq!(places.iter().map(|p| p.y).min(), Some(0));
        }
    }
}

#[test]
fn one_monitor_stays_where_it_is() {
    let one = [place(0, 0, 1920, 1080)];
    assert_eq!(beside(&one, 0, Side::Left), one);
    assert_eq!(dropped(&one, 0, 500, 500), one);
    assert_eq!(side_of(&one, 0), None);
    assert!(resized(&[], 0, 1, 1).is_empty());
}
