use super::*;
use crate::solid::tests::{ring, shell};

fn shot(turn: f32, tilt: f32, smooth: u32) -> Shot {
    Shot {
        view: View {
            turn,
            tilt,
            zoom: 1.0,
            shift: (0.0, 0.0),
        },
        size: (200, 160),
        radius: 70.0,
        middle: (100.0, 80.0),
        smooth,
    }
}

fn pixels(faces: &[[Point; 3]], shot: &Shot) -> Vec<[u8; 4]> {
    let ink = niwoe_tokens::Preview::PAPER;
    let (mut room, stop) = (Room::default(), AtomicBool::new(false));
    let image = draw(&shell(faces), shot, ink, &mut room, &stop).unwrap();
    image.data().as_chunks::<4>().0.to_vec()
}

#[test]
fn a_ring_has_a_hole_and_no_others() {
    // From above: its middle is open, all around it is closed.
    let half = std::f32::consts::FRAC_PI_2;
    for around in [24, 300, 1500] {
        let dots = pixels(&ring(around, around / 2), &shot(0.3, half, 1));
        for (i, dot) in dots.iter().enumerate() {
            let (x, y) = (i % 200, i / 200);
            let far = (x as f32 - 99.5).hypot(y as f32 - 79.5) / 70.0;
            let there = dot[3] == 255;
            assert!(dot[3] == 0 || there);
            // Its inner edge lies at 19 of 41, its outer one at 1.
            if far < 0.42 || far > 1.05 {
                assert!(!there, "{x} {y} of {around}");
            } else if (0.52..0.94).contains(&far) {
                assert!(there, "{x} {y} of {around}");
            }
        }
    }
}

#[test]
fn the_nearer_one_hides_the_other_and_light_comes_from_above() {
    let level = |z: f32, s: f32| {
        let p = |x: f32, y: f32| [x * s, y * s, z];
        [
            [p(-1., -1.), p(1., -1.), p(1., 1.)],
            [p(-1., -1.), p(1., 1.), p(-1., 1.)],
        ]
    };
    let half = std::f32::consts::FRAC_PI_2;
    let middle = 80 * 200 + 100;
    let both = [level(0.0, 20.0), level(6.0, 5.0)].concat();
    let turned = [level(6.0, 5.0), level(0.0, 20.0)].concat();
    let above = pixels(&both, &shot(0.0, half, 1));
    // The order they are in the file does not matter.
    assert_eq!(above, pixels(&turned, &shot(0.0, half, 1)));
    assert_eq!(above[middle][3], 255);
    // Smooth edges: some dots are only partly covered.
    let soft = pixels(&both, &shot(0.4, 0.8, 3));
    assert!(soft.iter().any(|d| (1..255).contains(&d[3])));
    assert!(soft.iter().all(|d| d[..3].iter().all(|v| *v <= d[3])));
}

#[test]
fn far_out_and_very_large_nothing_breaks_and_it_can_be_stopped() {
    let mut near = shot(1.0, 0.2, 1);
    (near.radius, near.middle) = (90_000.0, (-60_000.0, 40_000.0));
    pixels(&ring(60, 30), &near);
    near.radius = 4e9;
    pixels(&ring(60, 30), &near);
    let solid = shell(&ring(60, 30));
    let ink = niwoe_tokens::Preview::PAPER;
    let stop = AtomicBool::new(true);
    assert!(draw(&solid, &near, ink, &mut Room::default(), &stop).is_none());
}

/// How long it takes: `NIWOE_PREVIEW_SPEED=1 cargo test --release speed`.
#[test]
fn speed() {
    if std::env::var_os("NIWOE_PREVIEW_SPEED").is_none() {
        return;
    }
    let ink = niwoe_tokens::Preview::PAPER;
    for around in [200, 1000, 1400, 2200] {
        let faces = ring(around, around / 2);
        let start = std::time::Instant::now();
        let solid = shell(&faces);
        let made = start.elapsed();
        let mut room = Room::default();
        for (size, smooth) in [((1440, 1320), 1), ((1440, 1320), 3), ((3840, 2160), 1)] {
            let mut shot = shot(0.6, 0.45, smooth);
            (shot.size, shot.radius) = (size, size.1 as f32 * 0.44);
            shot.middle = (size.0 as f32 / 2.0, size.1 as f32 / 2.0);
            let mut times: Vec<_> = (0..9)
                .map(|_| {
                    let start = std::time::Instant::now();
                    draw(&solid, &shot, ink, &mut room, &AtomicBool::new(false)).unwrap();
                    start.elapsed()
                })
                .collect();
            times.sort();
            println!(
                "{} triangles, made in {made:?}: {size:?} x{smooth} in {:?}, at most {:?}",
                faces.len(),
                times[4],
                times[8],
            );
        }
    }
}
