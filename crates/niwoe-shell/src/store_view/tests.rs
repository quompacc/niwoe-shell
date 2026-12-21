//! Every page of the store fits the card, offers the right actions and
//! draws in both modes. `NIWOE_STORE_PREVIEW=dir` saves the pages as PNG.
use super::*;
use crate::launcher::DesktopApp;
use crate::store::scan::{Detail, DetailState, Scan, ScanState};
use crate::updates::{Job, Running, View};
use niwoe_config::ThemeConfig;
use std::collections::HashMap;

const SIZES: [(u32, u32); 2] = [(1200, 820), (1040, 700)];

fn light() -> ThemeConfig {
    let p = niwoe_tokens::Palette::LIGHT;
    let mut t = ThemeConfig::default();
    let c = &mut t.colors;
    (c.background, c.surface, c.surface_alt) = (p.background, p.surface, p.surface_alt);
    (c.accent, c.accent_alt, c.border) = (p.accent, p.accent_alt, p.border);
    (c.text, c.text_dim) = (p.text, p.text_dim);
    (c.error, c.warning, c.success) = (p.error, p.warning, p.success);
    t
}

/// Generated data: a long German description for GIMP, an English one
/// for Krita (not shown).
fn extra() -> niwoe_catalog::extra::Data {
    let tsv = "gimp\thttps://www.gimp.org/\tCC0-1.0\tGIMP ist ein freies Programm zur \
               Bearbeitung von Fotos und Bildern. Es eignet sich zum Retuschieren, für \
               Collagen und zum Malen, mit Ebenen, Masken und vielen Filtern.\\n• Ebenen, \
               Masken und Kanäle\\n• Werkzeuge zum Auswählen, Freistellen und Retuschieren\\n\
               • Liest und schreibt viele Formate, auch Photoshop-Dateien\\nMit Erweiterungen \
               in Python und Scheme lässt es sich an eigene Arbeitsabläufe anpassen.\tde\n\
               krita\thttps://krita.org/\tCC0-1.0\tKrita is a painting program.\ten\n";
    niwoe_catalog::extra::Data {
        details: niwoe_catalog::extra::parse_details(tsv),
        icons: Default::default(),
    }
}

/// The whole catalogue in the repository, Firefox and Thunderbird
/// installed with their desktop entries.
fn ui(section: crate::store::Section) -> crate::store::StoreUi {
    let pair = |v: &str, s: &str| (v.to_string(), s.to_string());
    let available: HashMap<_, _> = niwoe_catalog::builtin()
        .iter()
        .map(|e| (e.package.clone(), pair("1.4.2_1", "upstream summary")))
        .collect();
    let installed = HashMap::from([
        ("firefox".to_string(), pair("1.4.2_1", "Mozilla Firefox")),
        ("thunderbird".to_string(), pair("1.4.2_1", "Thunderbird")),
    ]);
    let owners = HashMap::from([
        ("firefox".to_string(), vec!["firefox.desktop".to_string()]),
        (
            "thunderbird".to_string(),
            vec!["thunderbird.desktop".to_string()],
        ),
    ]);
    let scan = Scan {
        available,
        installed,
        owners,
        repositories: vec![("https://repo-de.voidlinux.org/current".into(), true)],
        extra: std::sync::Arc::new(extra()),
        ..Default::default()
    };
    let apps: Vec<DesktopApp> = [("firefox", "Firefox"), ("thunderbird", "Thunderbird")]
        .iter()
        .map(|(id, name)| {
            let mut app = DesktopApp::new((*name).into(), vec![(*id).into()], false);
            app.desktop_id = format!("{id}.desktop");
            app
        })
        .collect();
    let mut ui = crate::store::StoreUi {
        open: true,
        section,
        scan: Some(std::sync::Arc::new(scan)),
        scan_state: ScanState::Ready,
        stale: true,
        ..Default::default()
    };
    ui.rebuild(&apps);
    ui.details.insert(
        "gimp".into(),
        DetailState::Ready(Detail {
            version: "3.2.8_3".into(),
            license: "GPL-3.0-or-later".into(),
            homepage: "https://www.gimp.org/".into(),
            repository: "https://repo-de.voidlinux.org/current".into(),
            description: "GNU image manipulation program".into(),
            installed_size: 142 << 20,
            plan: Some(niwoe_catalog::xbps::Plan {
                extra: 14,
                download: 38 << 20,
                installed_size: 142 << 20,
            }),
        }),
    );
    ui
}

fn running(package: &str) -> View {
    View {
        running: Some(Running {
            job: Job::Install(package.into()),
            phase: "download".into(),
            cancellable: true,
            fraction: 0.42,
            item: String::new(),
            cancel_requested: false,
        }),
        ..Default::default()
    }
}

/// The pages: name, the store's state, the package service's state.
fn pages() -> Vec<(&'static str, crate::store::StoreUi, View)> {
    use crate::store::Section;
    let detail = |package: &str| {
        let mut ui = ui(Section::Discover);
        ui.detail = Some(package.into());
        ui
    };
    let search = |query: &str| {
        let mut ui = ui(Section::Discover);
        ui.query = query.into();
        ui
    };
    let loading = crate::store::StoreUi {
        open: true,
        scan_state: ScanState::Loading,
        ..Default::default()
    };
    vec![
        ("entdecken", ui(Section::Discover), View::default()),
        ("installiert", ui(Section::Installed), View::default()),
        (
            "grafik",
            ui(Section::Category(niwoe_catalog::Category::Graphics)),
            View::default(),
        ),
        (
            "spiele",
            ui(Section::Category(niwoe_catalog::Category::Games)),
            View::default(),
        ),
        ("suche", search("bild"), View::default()),
        ("suche-leer", search("qqqq"), View::default()),
        ("detail-gimp", detail("gimp"), View::default()),
        ("detail-firefox", detail("firefox"), View::default()),
        ("detail-laedt", detail("krita"), View::default()),
        ("detail-ohne-text", detail("inkscape"), View::default()),
        ("detail-installiert-gerade", detail("gimp"), running("gimp")),
        (
            "entdecken-beschaeftigt",
            ui(Section::Discover),
            running("gimp"),
        ),
        ("aktualisierungen", ui(Section::Updates), View::default()),
        ("liest", loading, View::default()),
    ]
}

fn tree(
    width: u32,
    height: u32,
    ui: &crate::store::StoreUi,
    view: &View,
    config: &ThemeConfig,
) -> Box<dyn Widget> {
    let icons = crate::icons::IconCache::new();
    build_store_widget_tree(
        width,
        height,
        &StoreState {
            ui,
            updates: view,
            icons: &icons,
            glass_border: crate::ui::tokens::glass_border_from_config(config),
        },
        &crate::glass_kit::glass_theme(config),
    )
}

fn targets(width: u32, height: u32, root: &dyn Widget) -> Vec<(&'static str, Rect)> {
    let viewport = niwoe_ui::PixelSize { width, height };
    let layout = niwoe_ui::compute_layout(root, viewport).unwrap();
    crate::widget_traversal::focus_targets(root, &layout, viewport)
}

#[test]
fn every_page_keeps_its_controls_on_the_card_and_apart() {
    let sidebar = niwoe_tokens::ControlCenter::DEFAULT.sidebar_width;
    for (width, height) in SIZES {
        for (name, ui, view) in pages() {
            let root = tree(width, height, &ui, &view, &ThemeConfig::default());
            let found = targets(width, height, root.as_ref());
            for (i, (id, r)) in found.iter().enumerate() {
                assert!(
                    r.x >= 0 && r.y >= 0,
                    "{name} {width}x{height}: {id} at {r:?}"
                );
                assert!(
                    r.x + r.width <= width as i32 && r.y + r.height <= height as i32,
                    "{name} {width}x{height}: {id} leaves the card at {r:?}"
                );
                if r.x >= sidebar {
                    for (other, o) in &found[i + 1..] {
                        let apart = r.x + r.width <= o.x
                            || o.x + o.width <= r.x
                            || r.y + r.height <= o.y
                            || o.y + o.height <= r.y;
                        // An item's own pill sits inside the item.
                        let nested =
                            id.starts_with("store-open-") && other.starts_with("store-act-");
                        assert!(apart || nested, "{name}: {id} {r:?} overlaps {other} {o:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn pages_offer_what_one_can_do() {
    let (width, height) = SIZES[0];
    let ids = |name: &str| {
        let (_, ui, view) = pages().into_iter().find(|(n, ..)| *n == name).unwrap();
        let root = tree(width, height, &ui, &view, &ThemeConfig::default());
        targets(width, height, root.as_ref())
            .into_iter()
            .map(|(id, _)| id)
            .collect::<Vec<_>>()
    };
    let start = ids("entdecken");
    assert!(start.contains(&"store-nav-discover") && start.contains(&"store-nav-games"));
    assert!(start.contains(&"store-open-0") && start.contains(&"store-act-1"));
    // Firefox is installed: its tile has no "Installieren".
    let discover = ui(crate::store::Section::Discover);
    let listing = crate::store::listing(&discover);
    let firefox = listing
        .items
        .iter()
        .position(|p| p.package == "firefox")
        .unwrap();
    assert!(!start.contains(&ids::act_id(firefox).unwrap()));

    let gimp = ids("detail-gimp");
    assert!(gimp.contains(&ids::INSTALL) && gimp.contains(&ids::HOMEPAGE));
    // More of the category below the description.
    assert!(gimp.contains(&ids::similar_id(0).unwrap()));
    // Krita's description is English: none is shown, more programs are.
    let krita = ids("detail-laedt");
    assert!(krita.contains(&ids::similar_id(3).unwrap()));
    // Its homepage comes from the generated data while xbps is asked.
    assert!(krita.contains(&ids::HOMEPAGE));
    assert!(!gimp.contains(&ids::REMOVE));
    let firefox = ids("detail-firefox");
    assert!(firefox.contains(&ids::REMOVE) && firefox.contains(&ids::LAUNCH));
    assert!(!firefox.contains(&ids::INSTALL));
    // While a job runs nothing else starts; it can be cancelled.
    let busy = ids("detail-installiert-gerade");
    assert!(busy.contains(&ids::CANCEL) && !busy.contains(&ids::INSTALL));
    assert!(!ids("entdecken-beschaeftigt")
        .iter()
        .any(|id| id.starts_with("store-act-")));
    // Long lists page; the updates page is the former settings page.
    assert!(ids("installiert").contains(&"store-nav-installed"));
    assert!(ids("aktualisierungen").contains(&"updates-check"));
}

#[test]
fn every_page_draws_in_both_modes() {
    let dir = std::env::var("NIWOE_STORE_PREVIEW").ok();
    for (mode, config) in [("dunkel", ThemeConfig::default()), ("hell", light())] {
        for (width, height) in SIZES {
            for (name, ui, view) in pages() {
                let root = tree(width, height, &ui, &view, &config);
                let viewport = niwoe_ui::PixelSize { width, height };
                let layout = niwoe_ui::compute_layout(root.as_ref(), viewport).unwrap();
                let mut pixmap = tiny_skia::Pixmap::new(width, height).unwrap();
                crate::control_center::frame::paint_card(
                    &mut pixmap.as_mut(),
                    width,
                    height,
                    &config,
                );
                niwoe_ui::render(
                    root.as_ref(),
                    &layout,
                    &mut pixmap.as_mut(),
                    &crate::glass_kit::glass_theme(&config),
                    &|_| WidgetState::Idle,
                )
                .unwrap();
                if let Some(dir) = &dir {
                    pixmap
                        .save_png(format!("{dir}/store-{name}-{mode}-{width}x{height}.png"))
                        .unwrap();
                }
            }
        }
    }
}
