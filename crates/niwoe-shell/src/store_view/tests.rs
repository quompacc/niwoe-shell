//! Every page of the store fits the card, offers the right actions and
//! draws in both modes. `NIWOE_STORE_PREVIEW=dir` saves the pages as PNG.
use super::*;
use crate::launcher::DesktopApp;
use crate::store::scan::{Detail, DetailState, Scan, ScanState};
use crate::updates::{Job, Running, View};
use niwoe_config::ThemeConfig;
use niwoe_ui::Rect;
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
        .map(|e| (e.package.clone(), pair("1.4.2-1", "upstream summary")))
        .collect();
    let installed = HashMap::from([
        ("firefox".to_string(), pair("1.4.2-1", "Mozilla Firefox")),
        ("thunderbird".to_string(), pair("1.4.2-1", "Thunderbird")),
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
        repositories: vec![("extra".into(), true)],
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
            version: "3.2.8-3".into(),
            license: "GPL-3.0-or-later".into(),
            homepage: "https://www.gimp.org/".into(),
            repository: "extra".into(),
            description: "GNU image manipulation program".into(),
            installed_size: 142 << 20,
            plan: Some(niwoe_catalog::pacman::Plan {
                extra: 14,
                download: 38 << 20,
                installed_size: 142 << 20,
            }),
            needed_by: Vec::new(),
            flathub: None,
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

/// Flathub turned on: one program that far exceeds its sandbox, one
/// installed, one the store has from Arch.
fn with_flathub(section: crate::store::Section, detail: Option<&str>) -> crate::store::StoreUi {
    use niwoe_catalog::flathub::App;
    let app = |id: &str, name: &str, summary: &str, category: &str| App {
        id: id.into(),
        name: name.into(),
        summary: summary.into(),
        categories: vec![category.into()],
        desktop_id: format!("{id}.desktop"),
        license: "MIT".into(),
        homepage: "https://example.org/".into(),
        developer: "Beispiel GmbH".into(),
        ..Default::default()
    };
    let spotify = App {
        description: niwoe_catalog::extra::paragraphs("Musik hören, Listen anlegen."),
        ..app(
            "com.spotify.Client",
            "Spotify",
            "Musik aus dem Netz",
            "Audio",
        )
    };
    let mut ui = ui(section);
    let mut scan = (**ui.scan.as_ref().unwrap()).clone();
    scan.flathub = std::sync::Arc::new(crate::flathub::Scan {
        source: crate::flathub::Source::On,
        apps: vec![
            spotify.clone(),
            app("org.gimp.GIMP", "GIMP", "Bilder", "Graphics"),
            app("org.example.Zeichner", "Zeichner", "Zeichnen", "Graphics"),
        ],
        installed: HashMap::from([("org.example.Zeichner".into(), "2.1".into())]),
    });
    ui.scan = Some(std::sync::Arc::new(scan));
    ui.stale = true;
    ui.rebuild(&[]);
    ui.detail = detail.map(str::to_string);
    let metadata =
        "[Context]\nshared=network;\nsockets=x11;pulseaudio;\nfilesystems=xdg-music:ro;home;\n";
    ui.details.insert(
        "com.spotify.Client".into(),
        DetailState::Ready(Detail {
            license: "Proprietär".into(),
            homepage: "https://www.spotify.com".into(),
            installed_size: 14 << 20,
            plan: Some(niwoe_catalog::pacman::Plan {
                extra: 1,
                download: 445 << 20,
                installed_size: 14 << 20,
            }),
            flathub: Some(Box::new(crate::flathub::Facts {
                app: spotify,
                permissions: Some(niwoe_catalog::flatpak::permissions(metadata)),
                package: None,
                base_missing: true,
            })),
            ..Default::default()
        }),
    );
    ui
}

/// Flathub without a program of its own, as before or after turning it on.
fn flathub_empty(source: crate::flathub::Source) -> crate::store::StoreUi {
    let mut ui = ui(crate::store::Section::Flathub);
    let mut scan = (**ui.scan.as_ref().unwrap()).clone();
    scan.flathub = std::sync::Arc::new(crate::flathub::Scan {
        source,
        ..Default::default()
    });
    ui.scan = Some(std::sync::Arc::new(scan));
    ui
}

fn flathub_updates() -> View {
    let entry = |name: &str, current: &str, new: &str| crate::updates::Entry {
        name: name.into(),
        current: current.into(),
        new: new.into(),
        download: 9_800_000,
        effect: String::new(),
    };
    View {
        check: crate::updates::CheckState::Ready,
        flathub: vec![
            entry("org.example.Zeichner", "2.1", "2.2"),
            entry(crate::flathub::BASES, "", ""),
        ],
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
        (
            "flathub-aus",
            flathub_empty(crate::flathub::Source::Off),
            View::default(),
        ),
        (
            "flathub-leer",
            flathub_empty(crate::flathub::Source::On),
            View::default(),
        ),
        (
            "flathub-fehlt",
            flathub_empty(crate::flathub::Source::Missing),
            View::default(),
        ),
        (
            "flathub",
            with_flathub(Section::Flathub, None),
            View::default(),
        ),
        (
            "flathub-grafik",
            with_flathub(Section::Category(niwoe_catalog::Category::Graphics), None),
            View::default(),
        ),
        (
            "flathub-detail",
            with_flathub(Section::Discover, Some("com.spotify.Client")),
            View::default(),
        ),
        (
            "flathub-detail-fragt",
            with_flathub(Section::Discover, Some("org.example.Zeichner")),
            View::default(),
        ),
        (
            "flathub-updates",
            with_flathub(Section::Updates, None),
            flathub_updates(),
        ),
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
            window: Default::default(),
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
    // Its homepage comes from the generated data while pacman is asked.
    assert!(krita.contains(&ids::HOMEPAGE));
    assert!(!gimp.contains(&ids::REMOVE));
    let firefox = ids("detail-firefox");
    assert!(firefox.contains(&ids::REMOVE) && firefox.contains(&ids::LAUNCH));
    assert!(!firefox.contains(&ids::INSTALL));
    // What something else needs cannot be taken away.
    let (_, mut ui, view) = pages()
        .into_iter()
        .find(|(n, ..)| *n == "detail-firefox")
        .unwrap();
    let needed = Detail {
        needed_by: vec!["niwoe-desktop".into()],
        ..Default::default()
    };
    ui.details
        .insert("firefox".into(), DetailState::Ready(needed));
    let root = tree(width, height, &ui, &view, &ThemeConfig::default());
    let there = targets(width, height, root.as_ref());
    assert!(!there.iter().any(|(id, _)| *id == ids::REMOVE));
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
fn flathub_is_asked_for_marked_and_comes_after_arch() {
    let (width, height) = SIZES[0];
    let ids = |ui: &crate::store::StoreUi| {
        let root = tree(width, height, ui, &View::default(), &ThemeConfig::default());
        targets(width, height, root.as_ref())
            .into_iter()
            .map(|(id, _)| id)
            .collect::<Vec<_>>()
    };
    use crate::flathub::Source;
    let off = ids(&flathub_empty(Source::Off));
    assert!(off.contains(&ids::FLATHUB_ON) && !off.contains(&ids::FLATHUB_OFF));
    let on = ids(&flathub_empty(Source::On));
    assert!(on.contains(&ids::FLATHUB_OFF) && !on.contains(&ids::FLATHUB_ON));
    let missing = ids(&flathub_empty(Source::Missing));
    assert!(!missing.contains(&ids::FLATHUB_ON) && !missing.contains(&ids::FLATHUB_OFF));
    // With a program from it, it stays on.
    let used = with_flathub(crate::store::Section::Flathub, None);
    assert!(!ids(&used).contains(&ids::FLATHUB_OFF));

    // GIMP is there once, from Arch; Flathub's come last and say so.
    let graphics =
        crate::store::programs::in_category(&used.programs, niwoe_catalog::Category::Graphics);
    assert_eq!(graphics.iter().filter(|p| p.name == "GIMP").count(), 1);
    let last = graphics.last().unwrap();
    assert!(last.flathub && last.summary.starts_with("Flathub · "));
    assert_eq!(graphics.iter().filter(|p| p.flathub).count(), 1);

    // Installing needs the page to know what the program may access.
    let mut spotify = with_flathub(crate::store::Section::Discover, Some("com.spotify.Client"));
    assert!(ids(&spotify).contains(&ids::INSTALL));
    // Arch's own package comes first once it is known to be the same.
    if let Some(DetailState::Ready(d)) = spotify.details.get_mut("com.spotify.Client") {
        d.flathub.as_mut().unwrap().package = Some("spotify".into());
    }
    let both = ids(&spotify);
    assert!(both.contains(&ids::INSTALL_PACKAGE) && both.contains(&ids::INSTALL));
    spotify.details.clear();
    assert!(!ids(&spotify).contains(&ids::INSTALL));
}

/// "Zurück" was an action nothing led to.
#[test]
fn the_head_leads_back_and_to_the_steps() {
    let mut ui = ui(crate::store::Section::Discover);
    let ids = |ui: &crate::store::StoreUi| {
        let tree = tree(1200, 820, ui, &View::default(), &ThemeConfig::default());
        let found = targets(1200, 820, tree.as_ref()).into_iter();
        found.map(|(id, _)| id).collect::<Vec<_>>()
    };
    let start = ids(&ui);
    assert!(start.contains(&ids::HOME));
    assert!(!start.contains(&ids::BACK) && !start.contains(&ids::SECTION));
    ui.go(
        crate::store::Section::Discover,
        String::new(),
        Some("gimp".into()),
    );
    let page = ids(&ui);
    for id in [ids::HOME, ids::SECTION, ids::BACK] {
        assert!(page.contains(&id), "{id}");
        assert!(ids::action_for_id(id).is_some());
    }
    assert!(!page.contains(&ids::FORWARD));
    ui.step(false);
    assert!(ids(&ui).contains(&ids::FORWARD));
}

#[test]
fn every_page_draws_in_both_modes() {
    let dir = std::env::var("NIWOE_STORE_PREVIEW").ok();
    for (mode, config) in [("dunkel", ThemeConfig::default()), ("hell", light())] {
        for (width, height) in SIZES {
            for (name, ui, view) in pages() {
                let root = tree(width, height, &ui, &view, &config);
                let pixmap =
                    crate::settings_view::about_tests::paint(root.as_ref(), width, height, &config);
                if let Some(dir) = &dir {
                    pixmap
                        .save_png(format!("{dir}/store-{name}-{mode}-{width}x{height}.png"))
                        .unwrap();
                }
            }
        }
    }
}
