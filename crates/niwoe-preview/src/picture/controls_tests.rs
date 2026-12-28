use super::*;

fn said(window: (i32, i32)) -> Said {
    Said {
        name: "Bergsee am Morgen.jpg".into(),
        place: Some((3, 128)),
        percent: Some(42),
        window,
        frame: Buttons {
            minimize: true,
            fill: true,
            ..Buttons::default()
        },
        hover: Some(Item::Turn),
        pressed: false,
    }
}

#[test]
fn the_controls_fit_on_the_smallest_window() {
    for w in [V.min_width, 480, 560, 900] {
        let l = Layout::new(&said((w, V.min_height)));
        assert!(l.name.w >= M.name_room as f32, "{l:?}");
        for (item, r) in &l.buttons {
            let (x, y) = (f64::from(r.x + r.w / 2.0), f64::from(r.middle()));
            assert_eq!(l.hit(x, y), Some(*item));
            assert!(l.covers(x, y) && r.x >= l.name.right());
        }
        for pair in l.buttons.windows(2) {
            assert!(pair[1].1.right() <= pair[0].1.x);
        }
        for item in [
            Item::Frame(Button::Close),
            Item::Previous,
            Item::Next,
            Item::Fullscreen,
        ] {
            assert!(l.buttons.iter().any(|b| b.0 == item), "{w} {item:?}");
        }
    }
    let wide = Layout::new(&said((900, 600)));
    assert_eq!((wide.buttons.len(), wide.count.is_some()), (10, true));
}

#[test]
fn a_single_picture_has_no_steps_and_a_message_only_the_name() {
    let one = Said {
        place: None,
        ..said((800, 600))
    };
    let l = Layout::new(&one);
    assert!(!l.buttons.iter().any(|b| b.0 == Item::Next));
    let none = Said {
        percent: None,
        ..one
    };
    assert_eq!(Layout::new(&none).buttons.len(), 3);
}

/// `NIWOE_PREVIEW_PICTURES=<folder>` writes the bar in both modes.
#[test]
fn pictures() {
    let Ok(dir) = std::env::var("NIWOE_PREVIEW_PICTURES") else {
        return;
    };
    let _scale = niwoe_ui::scale::enter(niwoe_ui::Scale::whole(2));
    let mut faces = Faces::load("Inter").unwrap();
    for mode in ["dark", "light"] {
        let style = Style::load(mode);
        for w in [V.min_width, 760] {
            let said = said((w, V.min_height));
            let layout = Layout::new(&said);
            let mut all = tiny_skia::Pixmap::new(w as u32 * 2, V.min_height as u32 * 2).unwrap();
            let blue = niwoe_tokens::Viewer::SEE_THROUGH;
            all.fill(tiny_skia::Color::from_rgba8(blue.r, blue.g, blue.b, 255));
            niwoe_tokens::corners::with_square(mode == "light", || {
                let bytes = all.data_mut();
                let mut out =
                    niwoe_ui::scale::canvas(bytes, w as u32, V.min_height as u32).unwrap();
                bar(&mut out, &layout, &said, &style, &mut faces);
            });
            all.save_png(format!("{dir}/bild-{mode}-{w}.png")).unwrap();
        }
    }
}
