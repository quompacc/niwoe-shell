use super::*;
use crate::start_menu::{list, Recent};

fn apps() -> Vec<DesktopApp> {
    [
        ("Bildbearbeitung GIMP", "gimp"),
        ("Dateimanager Thunar", "org.xfce.thunar"),
        ("Drucker", "printer"),
        ("FeatherPad", "featherpad"),
        ("Firefox", "firefox"),
        ("KeePassXC", "keepassxc"),
        ("kitty", "kitty"),
        ("LibreOffice Writer", "libreoffice-writer"),
        ("mpv", "mpv"),
        ("Rechner", "org.gnome.Calculator"),
        ("Taskmanager", "org.xfce.taskmanager"),
        ("Thunderbird", "thunderbird"),
        ("Übersetzer mit einem wirklich langen Namen", "none"),
        ("Zeichen", "none"),
    ]
    .map(|(name, icon)| {
        let mut app = DesktopApp::new(name.into(), vec![name.to_lowercase()], false);
        app.icon_name = Some(icon.into());
        app
    })
    .into()
}

fn menu(apps: &[DesktopApp], recent: usize) -> StartMenu {
    let (order, lines) = list(apps, |_| false);
    let names = ["Umzug Checkliste.odt", "Einkaufsliste.txt", "Foto.jpg"];
    let recent = names.iter().cycle().take(recent).map(|name| Recent {
        name: name.to_string(),
        path: name.into(),
    });
    StartMenu {
        apps: order,
        lines,
        recent: recent.collect(),
        ..Default::default()
    }
}

#[test]
fn every_part_has_its_place_and_is_hit_there() {
    let apps = apps();
    for (height, pinned, recent) in [(684, 3, 3), (684, 40, 9), (560, 0, 0), (560, 12, 6)] {
        let menu = menu(&apps, recent);
        let l = layout(720, height, &menu, pinned);
        let mut rects: Vec<(usize, Rect)> = l
            .lines(&menu)
            .filter_map(|(line, rect)| match line {
                Line::App(at) => Some((at, rect)),
                Line::Letter(_) => None,
            })
            .collect();
        rects.extend((0..l.order.tiles).map(|i| (l.order.tile(i), l.tile(i))));
        rects.extend((0..l.order.recent).map(|i| (l.order.recent(i), l.recent(i))));
        rects.push((l.order.store(), l.store));
        rects.extend((0..6).map(|i| (l.order.session(i), l.session(i))));
        for (index, r) in &rects {
            assert!(r.x >= 0 && r.x + r.width <= 720 && r.y + r.height <= height as i32);
            for (x, y) in [(r.x, r.y), (r.x + r.width - 1, r.y + r.height - 1)] {
                assert_eq!(l.hit(&menu, x, y), Some(*index), "{height}/{pinned}");
            }
        }
        assert!(l.order.recent == 0 || l.recent(l.order.recent - 1).y < l.store.y);
    }
}

#[test]
fn a_program_knows_whether_it_is_pinned() {
    let apps = apps();
    let menu = menu(&apps, 0);
    let pinned = [crate::tasks::pin_of(&apps[4])];
    let program = |stop| {
        let target = menu.target(stop, &apps)?;
        crate::hub_state::program_of(&target, &apps, &pinned)
    };
    let at = menu.apps.iter().position(|&i| i == 4).unwrap();
    for stop in [Stop::App(at), Stop::Tile(0)] {
        let (app, pin) = program(stop).unwrap();
        assert_eq!((app.label.as_str(), pin), ("Firefox", Some(0)));
    }
    assert_eq!(program(Stop::App(0)).unwrap().1, None);
    assert!(program(Stop::Store).is_none());
}

/// `NIWOE_HUB_PREVIEW=dir` saves the pictures.
#[test]
fn the_menu_draws_its_selection_and_an_armed_button() {
    let apps = apps();
    let mut icons = crate::icons::IconCache::new();
    if std::env::var("NIWOE_HUB_PREVIEW").is_ok() {
        let names: Vec<&str> = apps.iter().filter_map(|a| a.icon_name.as_deref()).collect();
        for size in [H.app_icon_size, H.tile_icon_size] {
            crate::output_scale::warm(&mut icons, &names, size as u32);
        }
    }
    let pins: Vec<PinnedApp> = apps.iter().take(6).map(crate::tasks::pin_of).collect();
    let (config, mut seen) = (niwoe_config::ThemeConfig::default(), Vec::new());
    for (name, height, pinned, recent) in [
        ("voll", 684, 6, 3),
        ("niedrig", 560, 6, 6),
        ("leer", 684, 0, 0),
    ] {
        let menu = menu(&apps, recent);
        let order = layout(720, height, &menu, pinned).order;
        for (state, selected, armed) in [
            ("ruhe", None, None),
            ("wahl", Some(2), None),
            ("knopf", Some(order.session(4)), None),
            ("frage", Some(order.session(4)), Some("power-restart")),
            ("neustart", None, None),
        ] {
            let input = crate::hub_view::HubInput {
                pinned: &[],
                windows: &[],
                focused_window: None,
                hardware: &[],
                apps: &[],
                icons: &icons,
                selected: None,
                hovered: None,
                searching: false,
                central: false,
                query: "",
                results: &[],
                shortcuts: &[],
                store_note: "",
                clipboard: None,
                start: Some(Input {
                    menu: &menu,
                    apps: &apps,
                    pinned: &pins[..pinned],
                    icons: &icons,
                    selected,
                    hovered: None,
                    user: "user",
                    armed,
                    needed: (state == "neustart").then_some("power-restart"),
                    restart: (state == "neustart")
                        .then_some("Ein Neustart schließt ein Update ab."),
                }),
            };
            let mut canvas = vec![0; (720 * height * 4) as usize];
            crate::bar_place::with_layout(niwoe_config::DesktopLayout::Compact, || {
                crate::hub_view::draw_hub(&mut canvas, 720, height, &input, &config);
            });
            assert!(!seen.contains(&canvas), "{name} {state} looks like another");
            if let Ok(dir) = std::env::var("NIWOE_HUB_PREVIEW") {
                let mut shot = canvas.clone();
                for p in shot.as_chunks_mut::<4>().0 {
                    p.swap(0, 2);
                }
                let size = tiny_skia::IntSize::from_wh(720, height).unwrap();
                let shot = tiny_skia::Pixmap::from_vec(shot, size).unwrap();
                shot.save_png(format!("{dir}/start-{name}-{state}.png"))
                    .unwrap();
            }
            seen.push(canvas);
        }
    }
}
