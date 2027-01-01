use super::search::{hit_result, place, Placed};
use super::*;
use crate::hub_state::{Group, ResultRow, Target};

const W: u32 = niwoe_tokens::StartMenu::DEFAULT.width as u32;
const HT: u32 = niwoe_tokens::StartMenu::DEFAULT.height as u32;

fn windows(n: usize) -> Vec<WindowInfo> {
    (0..n)
        .map(|i| WindowInfo {
            id: format!("w{i}"),
            workspace: 1 + i as u8 % 2,
            output: None,
            workspace_name: None,
            title: format!("Dokument {i}"),
            app_id: Some("kitty".into()),
            minimized: false,
            waiting: false,
        })
        .collect()
}

fn rows(groups: &[(Group, usize)]) -> Vec<ResultRow> {
    groups
        .iter()
        .flat_map(|&(group, n)| {
            (0..n).map(move |i| ResultRow {
                target: Target::App(format!("{group:?}{i}")),
                group,
                title: format!("Treffer {i}"),
                detail: "Programm".into(),
                matched: Some((0, 2)),
            })
        })
        .collect()
}

#[test]
fn result_list_keeps_the_selection_in_view() {
    let list = rows(&[(Group::Apps, 9), (Group::Windows, 3), (Group::Settings, 4)]);
    for selected in 0..list.len() {
        let mut seen = false;
        let mut last_bottom = 0;
        place(&list, selected, W, HT, |p| {
            let r = match p {
                Placed::Heading(_, r) => r,
                Placed::Row(i, r) => {
                    seen |= i == selected;
                    r
                }
            };
            assert!(r.y >= last_bottom, "lines overlap");
            last_bottom = r.y + r.height;
        });
        assert!(seen, "row {selected} not shown");
        assert!(last_bottom <= HT as i32 - H.padding - H.hint_height);
    }
}

#[test]
fn result_clicks_use_the_drawn_rows() {
    let list = rows(&[(Group::Apps, 2), (Group::Settings, 2)]);
    let mut placed = Vec::new();
    place(&list, 0, W, HT, |p| {
        if let Placed::Row(i, r) = p {
            placed.push((i, r));
        }
    });
    assert_eq!(placed.len(), 4);
    for (i, r) in placed {
        assert_eq!(hit_result(r.x + 4, r.y + 4, W, HT, &list, 0), Some(i));
    }
    assert_eq!(hit_result(2, 2, W, HT, &list, 0), None);
}

/// The search with shortcut results; `NIWOE_HUB_PREVIEW=dir` saves it.
#[test]
fn hub_draws_shortcut_results() {
    let shortcuts = crate::shortcuts::tests::shipped();
    let wins = windows(2);
    let icons = crate::icons::IconCache::new();
    let apps = [crate::launcher::DesktopApp::new(
        "Fensterputzer".into(),
        vec!["fensterputzer".into()],
        false,
    )];
    let hidden = std::collections::HashSet::new();
    let sources = crate::hub_state::Sources {
        windows: &wins,
        apps: &apps,
        hidden: &hidden,
        shortcuts: &shortcuts,
        store: &[],
    };
    let results = crate::hub_state::search(&sources, "fenster");
    assert!(results.iter().any(|r| r.group == Group::Shortcuts));
    let first_shortcut = results
        .iter()
        .position(|r| r.group == Group::Shortcuts)
        .unwrap();
    {
        for (mode, p) in [
            ("dark", niwoe_tokens::Palette::DARK),
            ("light", niwoe_tokens::Palette::LIGHT),
        ] {
            let mut config = niwoe_config::ThemeConfig::default();
            let c = &mut config.colors;
            (c.background, c.surface, c.surface_alt) = (p.background, p.surface, p.surface_alt);
            (c.accent, c.accent_alt, c.border) = (p.accent, p.accent_alt, p.border);
            (c.text, c.text_dim) = (p.text, p.text_dim);
            let input = HubInput {
                windows: &wins,
                apps: &apps,
                icons: &icons,
                selected: Some(first_shortcut),
                hovered: None,
                query: "fenster",
                results: &results,
                shortcuts: &shortcuts,
                clipboard: None,
                start: None,
            };
            let mut canvas = vec![0; (W * HT * 4) as usize];
            draw_hub(&mut canvas, W, HT, &input, &config);
            if let Ok(dir) = std::env::var("NIWOE_HUB_PREVIEW") {
                for p in canvas.as_chunks_mut::<4>().0 {
                    p.swap(0, 2);
                }
                tiny_skia::Pixmap::from_vec(canvas, tiny_skia::IntSize::from_wh(W, HT).unwrap())
                    .unwrap()
                    .save_png(format!("{dir}/hub-search-{mode}.png"))
                    .unwrap();
            }
        }
    }
}

/// The clipboard history; `NIWOE_HUB_PREVIEW=dir` saves it.
#[test]
fn hub_draws_the_clipboard_history() {
    use crate::clipboard::tests::{png, text};
    let mut history = crate::clipboard::History::default();
    history.add(text("https://archlinux.org/packages/"));
    history.add(png(1920, 1080));
    history.add(text(
        "Sehr geehrte Damen und Herren,\n\nanbei die Rechnung.\n",
    ));
    history.add(text("sudo pacman -Syu"));
    let icons = crate::icons::IconCache::new();
    let config = niwoe_config::ThemeConfig::default();
    let mut empty = Vec::new();
    for (name, query, on) in [
        ("clipboard", "", true),
        ("clipboard-search", "rechnung", true),
    ] {
        let results = history.rows(query, on);
        let input = HubInput {
            windows: &[],
            apps: &[],
            icons: &icons,
            selected: Some(0),
            hovered: None,
            query,
            results: &results,
            shortcuts: &[],
            clipboard: Some(&history),
            start: None,
        };
        let mut canvas = vec![0; (W * HT * 4) as usize];
        draw_hub(&mut canvas, W, HT, &input, &config);
        assert_ne!(canvas, empty, "{name}");
        if let Ok(dir) = std::env::var("NIWOE_HUB_PREVIEW") {
            let mut shot = canvas.clone();
            for p in shot.as_chunks_mut::<4>().0 {
                p.swap(0, 2);
            }
            tiny_skia::Pixmap::from_vec(shot, tiny_skia::IntSize::from_wh(W, HT).unwrap())
                .unwrap()
                .save_png(format!("{dir}/hub-{name}.png"))
                .unwrap();
        }
        empty = canvas;
    }
}

/// Wherever the Hub shows a program there is its menu, to pin it as well.
#[test]
fn every_program_of_the_hub_has_a_menu() {
    use crate::hub_state::program_of;
    let app = |name: &str| {
        crate::launcher::DesktopApp::new(name.into(), vec![name.to_lowercase()], false)
    };
    let apps = ["Firefox", "GIMP", "Kitty"].map(app);
    let pins = [crate::tasks::pin_of(&apps[1])];
    let sources = crate::hub_state::Sources {
        windows: &[],
        apps: &apps,
        hidden: &Default::default(),
        shortcuts: &[],
        store: &[],
    };
    for (query, count) in [("", 0), ("fire", 1), ("gimp", 1)] {
        let found = crate::hub_state::search(&sources, query);
        assert_eq!(found.len(), count);
        for (i, row) in found.iter().enumerate() {
            let (app, pin) = program_of(&row.target, &apps, &pins).expect("a menu");
            assert_eq!(app.label, row.title);
            assert_eq!(pin, (row.title == "GIMP").then_some(0));
            let at = super::search::result_rect(i, (W, HT), &found, i).expect("in sight");
            let hit = hit_result(at.x + 3, at.y + 3, W, HT, &found, i);
            assert_eq!(hit, Some(i));
        }
    }
}
