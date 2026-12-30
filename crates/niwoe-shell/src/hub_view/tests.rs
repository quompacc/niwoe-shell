use super::search::{hit_result, place, Placed};
use super::*;
use crate::hub_state::{Group, ResultRow, Target};

const W: u32 = H.width as u32;
const HT: u32 = H.height as u32;

fn pinned(n: usize) -> Vec<PinnedApp> {
    [
        "Dateien",
        "Browser",
        "Terminal",
        "Einstellungen",
        "Texteditor",
        "Musik",
        "Bilder",
        "Rechner",
        "Neun",
    ]
    .iter()
    .take(n)
    .map(|label| PinnedApp {
        label: (*label).into(),
        program: label.to_lowercase(),
        args: Vec::new(),
        terminal: false,
        icon_name: None,
    })
    .collect()
}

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

fn inside(r: &Rect, outer: &Rect) -> bool {
    r.x >= outer.x
        && r.y >= outer.y
        && r.x + r.width <= outer.x + outer.width
        && r.y + r.height <= outer.y + outer.height
}

#[test]
fn layout_fills_the_card_without_overlaps() {
    let l = layout(W);
    let card = Rect {
        x: H.padding,
        y: H.padding,
        width: W as i32 - 2 * H.padding,
        height: HT as i32 - 2 * H.padding,
    };
    assert_eq!(l.device.y + l.device.height, HT as i32 - H.padding);
    for r in l.tiles.iter().chain(&l.rows).chain([&l.search, &l.device]) {
        assert!(inside(r, &card), "{r:?} outside the card");
    }
    let last_tile = l.tiles[H.tiles() - 1];
    assert!(last_tile.x + last_tile.width + H.column_gap <= l.rows[0].x);
    // The store's card spans the programs column below the tiles and ends
    // level with the last window row.
    let store = l.store_card;
    assert!(inside(&store, &card));
    assert_eq!(store.x, l.tiles[0].x);
    assert_eq!(store.x + store.width, last_tile.x + last_tile.width);
    assert!(store.y >= last_tile.y + last_tile.height + H.tile_gap);
    let last_row = l.rows[H.window_rows as usize - 1];
    assert_eq!(store.y + store.height, last_row.y + last_row.height);
    assert!(store.y + store.height + H.section_gap <= l.settings_label.y);
    let last_chip = l.chips[H.chip_columns as usize - 1];
    assert!(inside(&last_chip, &card));
    assert!(last_chip.y + last_chip.height + H.section_gap <= l.device_label.y);
    assert!(inside(&l.all_settings, &l.settings_label));
    assert!(inside(&l.all_apps, &l.apps_label));
    assert!(inside(&l.all_windows, &l.windows_label));
}

#[test]
fn clicks_at_rest_hit_tiles_windows_and_links() {
    let l = layout(W);
    let wins = windows(5);
    let order = RestOrder::new(8, wins.len());
    let at = |r: Rect| (r.x + r.width / 2, r.y + r.height / 2);
    let (x, y) = at(l.tiles[3]);
    assert_eq!(
        hit_rest(x, y, W, 8, &wins),
        Some((Some(3), Target::Pinned(3)))
    );
    // A tile without a pinned program is empty.
    assert_eq!(hit_rest(x, y, W, 3, &wins), None);
    let (x, y) = at(l.chips[2]);
    assert_eq!(
        hit_rest(x, y, W, 8, &wins),
        Some((Some(order.chip(2)), Target::Settings(SETTINGS_CHIPS[2])))
    );
    // The links beside the settings heading follow the settings row.
    let empty = RestOrder::new(0, 0);
    let (x, y) = at(l.shortcuts_link);
    assert_eq!(
        hit_rest(x, y, W, 0, &[]),
        Some((
            Some(empty.link(0)),
            Target::Settings(SettingsCategory::Shortcuts)
        ))
    );
    let (x, y) = at(l.all_settings);
    assert_eq!(
        hit_rest(x, y, W, 0, &[]),
        Some((Some(empty.link(1)), Target::SettingsHome))
    );
    let (x, y) = at(l.rows[2]);
    assert_eq!(
        hit_rest(x, y, W, 8, &wins),
        Some((Some(order.row(2)), Target::Window("w2".into())))
    );
    // The heading links have their place in the keyboard order too.
    let (x, y) = at(l.all_apps);
    assert_eq!(
        hit_rest(x, y, W, 8, &wins),
        Some((Some(order.all_apps()), Target::AllApps))
    );
    let (x, y) = at(l.store_card);
    assert_eq!(
        hit_rest(x, y, W, 8, &wins),
        Some((
            Some(order.store()),
            Target::Store(crate::store::Section::Discover)
        ))
    );
    let (x, y) = at(l.all_windows);
    assert_eq!(
        hit_rest(x, y, W, 8, &wins),
        Some((order.all_windows(), Target::AllWindows))
    );
    // "Alle anzeigen" only appears when windows are left over.
    assert_eq!(hit_rest(x, y, W, 8, &windows(3)), None);
    let (x, y) = at(l.device);
    assert_eq!(hit_rest(x, y, W, 8, &wins), None);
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

/// Draws the Hub at rest and searching; `NIWOE_HUB_PREVIEW=dir` saves both.
#[test]
fn hub_draws_rest_and_search() {
    let pins = pinned(8);
    let wins = windows(4);
    let hardware = vec![
        (
            Part::Processor,
            "Intel Core i9-14900 · 32 Threads".to_string(),
        ),
        (Part::Graphics, "NVIDIA GeForce RTX 4070 SUPER".to_string()),
        (Part::Memory, "62 GiB".to_string()),
        (Part::Disk, "WD_BLACK SN770 · 2 TB".to_string()),
        (Part::System, "Void Linux · NIWOE 0.5.1".to_string()),
    ];
    let results = rows(&[(Group::Apps, 2), (Group::Windows, 1), (Group::Settings, 2)]);
    let icons = crate::icons::IconCache::new();
    let config = niwoe_config::ThemeConfig::default();
    for (name, searching) in [("rest", false), ("search", true)] {
        let input = HubInput {
            pinned: &pins,
            windows: &wins,
            focused_window: Some("w0"),
            hardware: &hardware,
            apps: &[],
            icons: &icons,
            selected: searching.then_some(0),
            hovered: None,
            searching,
            central: false,
            query: if searching { "te" } else { "" },
            results: &results,
            shortcuts: &[],
            store_note: "Neue Programme entdecken",
            clipboard: None,
            start: None,
        };
        let mut canvas = vec![0; (W * HT * 4) as usize];
        draw_hub(&mut canvas, W, HT, &input, &config);
        let center = ((HT / 2 * W + W / 2) * 4 + 3) as usize;
        assert_ne!(canvas[center], 0, "{name}: card not painted");
        if let Ok(dir) = std::env::var("NIWOE_HUB_PREVIEW") {
            for p in canvas.as_chunks_mut::<4>().0 {
                p.swap(0, 2);
            }
            tiny_skia::Pixmap::from_vec(canvas, tiny_skia::IntSize::from_wh(W, HT).unwrap())
                .unwrap()
                .save_png(format!("{dir}/hub-{name}.png"))
                .unwrap();
        }
    }
}

/// The search with shortcut results, and the rest with the link
/// "Tastenkürzel ›" chosen by keyboard; `NIWOE_HUB_PREVIEW=dir` saves them.
#[test]
fn hub_draws_shortcut_results_and_links() {
    let shortcuts = crate::shortcuts::tests::shipped();
    let pins = pinned(8);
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
    let rest_link = RestOrder::new(8, 2).link(0);
    for (name, searching, selected) in [
        ("search-shortcuts", true, Some(first_shortcut)),
        ("rest-links", false, Some(rest_link)),
    ] {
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
                pinned: &pins,
                windows: &wins,
                focused_window: None,
                hardware: &[],
                apps: &apps,
                icons: &icons,
                selected,
                hovered: None,
                searching,
                central: false,
                query: if searching { "fenster" } else { "" },
                results: &results,
                shortcuts: &shortcuts,
                store_note: "3 Aktualisierungen bereit",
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
                    .save_png(format!("{dir}/hub-{name}-{mode}.png"))
                    .unwrap();
            }
        }
    }
}

/// The store's card below the tiles with 0, 3 and 5 windows, at rest,
/// under the pointer and chosen by keyboard, in both modes;
/// `NIWOE_HUB_PREVIEW=dir` saves them.
#[test]
fn hub_draws_the_store_card_in_every_state() {
    let pins = pinned(3);
    let icons = crate::icons::IconCache::new();
    for count in [0, 3, 5] {
        let wins = windows(count);
        let order = RestOrder::new(pins.len(), count);
        let at = order.store();
        for (state, selected, hovered) in [
            ("ruhe", None, None),
            ("zeiger", None, Some(at)),
            ("fokus", Some(at), None),
        ] {
            for (mode, p) in [
                ("dunkel", niwoe_tokens::Palette::DARK),
                ("hell", niwoe_tokens::Palette::LIGHT),
            ] {
                let mut config = niwoe_config::ThemeConfig::default();
                let c = &mut config.colors;
                (c.background, c.surface, c.surface_alt) = (p.background, p.surface, p.surface_alt);
                (c.accent, c.accent_alt, c.border) = (p.accent, p.accent_alt, p.border);
                (c.text, c.text_dim) = (p.text, p.text_dim);
                let input = HubInput {
                    pinned: &pins,
                    windows: &wins,
                    focused_window: None,
                    hardware: &[],
                    apps: &[],
                    icons: &icons,
                    selected,
                    hovered,
                    searching: false,
                    central: false,
                    query: "",
                    results: &[],
                    shortcuts: &[],
                    store_note: if count == 5 {
                        "3 Aktualisierungen bereit"
                    } else {
                        "Neue Programme entdecken"
                    },
                    clipboard: None,
                    start: None,
                };
                let mut canvas = vec![0; (W * HT * 4) as usize];
                draw_hub(&mut canvas, W, HT, &input, &config);
                let l = layout(W);
                let mid = ((l.store_card.y + l.store_card.height / 2) as u32 * W
                    + (l.store_card.x + l.store_card.width / 2) as u32)
                    * 4;
                assert_ne!(canvas[mid as usize + 3], 0, "card not painted");
                if let Ok(dir) = std::env::var("NIWOE_HUB_PREVIEW") {
                    for p in canvas.as_chunks_mut::<4>().0 {
                        p.swap(0, 2);
                    }
                    let size = tiny_skia::IntSize::from_wh(W, HT).unwrap();
                    tiny_skia::Pixmap::from_vec(canvas, size)
                        .unwrap()
                        .save_png(format!("{dir}/hub-store-{count}-{state}-{mode}.png"))
                        .unwrap();
                }
            }
        }
    }
}

/// The clipboard history; `NIWOE_HUB_PREVIEW=dir` saves it.
#[test]
fn hub_draws_the_clipboard_history() {
    use crate::clipboard::tests::{png, text};
    let mut history = crate::clipboard::History::default();
    history.add(text("https://voidlinux.org/packages/"));
    history.add(png(1920, 1080));
    history.add(text(
        "Sehr geehrte Damen und Herren,\n\nanbei die Rechnung.\n",
    ));
    history.add(text("sudo xbps-install -Su"));
    let icons = crate::icons::IconCache::new();
    let config = niwoe_config::ThemeConfig::default();
    let mut empty = Vec::new();
    for (name, query, on) in [
        ("clipboard", "", true),
        ("clipboard-search", "rechnung", true),
    ] {
        let results = history.rows(query, on);
        let input = HubInput {
            central: false,
            pinned: &[],
            windows: &[],
            focused_window: None,
            hardware: &[],
            apps: &[],
            icons: &icons,
            selected: Some(0),
            hovered: None,
            searching: true,
            query,
            results: &results,
            shortcuts: &[],
            store_note: "",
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
    // "Alle Programme", and what the search finds.
    for (query, count) in [("", 3), ("fire", 1)] {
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
    let tile = layout(W).tiles[0];
    let (_, target) = hit_rest(tile.x + 3, tile.y + 3, W, 1, &[]).unwrap();
    assert_eq!(program_of(&target, &apps, &pins).unwrap().1, Some(0));
}
