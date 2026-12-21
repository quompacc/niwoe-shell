//! The store's page "Aktualisierungen" in every state: it fits the card,
//! offers the right actions, and draws in both modes.
//! `NIWOE_STORE_PREVIEW=dir` saves the states as PNG.
use super::*;
use crate::updates::{CheckState, Entry, Finished, Job, Running, Service, View};
use niwoe_config::ThemeConfig;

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

fn entry(name: &str, current: &str, new: &str, download: u64, effect: &str) -> Entry {
    Entry {
        name: name.into(),
        current: current.into(),
        new: new.into(),
        download,
        effect: effect.into(),
    }
}

fn ready(many: bool) -> View {
    let mut entries = vec![
        entry("cairo", "1.18.4_1", "1.18.6_1", 679_646, ""),
        entry("glib", "2.88.3_2", "2.88.3_3", 3_482_669, ""),
        entry(
            "linux6.18",
            "6.18.68_1",
            "6.18.69_1",
            182_842_316,
            "restart",
        ),
        entry("niri", "26.04_1", "26.04_2", 9_100_000, "relogin"),
    ];
    if many {
        for i in 0..40 {
            entries.push(entry(&format!("paket-{i}"), "1.0_1", "1.1_1", 1000, ""));
        }
    }
    View {
        service: Service::Available,
        snapshots: Some((false, "ext4".into())),
        check: CheckState::Ready,
        entries,
        checked_at: Some("14:02".into()),
        ..View::default()
    }
}

fn log() -> std::collections::VecDeque<String> {
    (0..60)
        .map(|i| format!("cairo-1.18.6_1: unpacking ... Zeile {i} {}", "x".repeat(i)))
        .collect()
}

fn states() -> Vec<(&'static str, View)> {
    let running = View {
        running: Some(Running {
            job: crate::updates::Job::Update,
            phase: "downloading".into(),
            cancellable: true,
            fraction: 0.42,
            item: "linux6.18".into(),
            cancel_requested: false,
        }),
        log: log(),
        ..ready(false)
    };
    let committed = View {
        running: Some(Running {
            job: crate::updates::Job::Update,
            phase: "unpacking".into(),
            cancellable: false,
            fraction: 0.6,
            item: "glib".into(),
            cancel_requested: false,
        }),
        log_open: true,
        log: log(),
        ..ready(false)
    };
    let done = View {
        entries: vec![],
        finished: Some(Finished {
            success: true,
            snapshot: "niwoe-20261220-143005-update".into(),
            effect: "restart".into(),
            changed: vec!["cairo".into(), "linux6.18".into()],
            ..Finished::default()
        }),
        snapshots: Some((true, "btrfs".into())),
        log: log(),
        ..ready(false)
    };
    let failed = View {
        finished: Some(Finished {
            code: "snapshot-failed".into(),
            detail: "No space left on device".into(),
            ..Finished::default()
        }),
        snapshots: Some((true, "btrfs".into())),
        ..ready(false)
    };
    let installing = View {
        running: Some(Running {
            job: Job::Install("gimp".into()),
            phase: "downloading".into(),
            cancellable: true,
            fraction: 0.3,
            item: "gimp".into(),
            cancel_requested: false,
        }),
        ..ready(false)
    };
    let installed = View {
        finished: Some(Finished {
            job: Job::Install("gimp".into()),
            success: true,
            ..Finished::default()
        }),
        ..ready(false)
    };
    vec![
        ("installing", installing),
        ("installed", installed),
        (
            "checking",
            View {
                check: CheckState::Checking,
                ..View::default()
            },
        ),
        ("ready", ready(false)),
        ("many", ready(true)),
        ("running", running),
        ("committed-log", committed),
        ("done", done),
        ("failed", failed),
        (
            "check-failed",
            View {
                service: Service::Available,
                check: CheckState::Failed("network".into()),
                ..View::default()
            },
        ),
        (
            "no-service",
            View {
                service: Service::Missing,
                ..ready(false)
            },
        ),
    ]
}

/// The page "Aktualisierungen", now in the store.
fn tree(width: u32, height: u32, view: &View, config: &ThemeConfig) -> Box<dyn Widget> {
    let ui = crate::store::StoreUi {
        open: true,
        section: crate::store::Section::Updates,
        ..Default::default()
    };
    let icons = crate::icons::IconCache::new();
    crate::store_view::build_store_widget_tree(
        width,
        height,
        &crate::store_view::StoreState {
            ui: &ui,
            updates: view,
            icons: &icons,
            glass_border: crate::ui::tokens::glass_border_from_config(config),
        },
        &crate::glass_kit::glass_theme(config),
    )
}

#[test]
fn every_state_fits_and_offers_the_right_actions() {
    for (name, view) in states() {
        for (width, height) in SIZES {
            let viewport = niwoe_ui::PixelSize { width, height };
            let root = tree(width, height, &view, &ThemeConfig::default());
            let layout = niwoe_ui::compute_layout(root.as_ref(), viewport).unwrap();
            let targets = crate::widget_traversal::focus_targets(root.as_ref(), &layout, viewport);
            for (id, r) in &targets {
                assert!(
                    r.x >= 0
                        && r.y >= 0
                        && r.x + r.width <= width as i32
                        && r.y + r.height <= height as i32,
                    "{name} {width}x{height}: {id} at {r:?}"
                );
            }
            let has = |id: &str| targets.iter().any(|(t, _)| *t == id);
            assert_eq!(has("updates-install"), view.can_install(), "{name}");
            // A store job is cancelled on its program's page.
            assert_eq!(
                has("updates-cancel"),
                view.running
                    .as_ref()
                    .is_some_and(|r| r.cancellable && r.job == Job::Update),
                "{name}"
            );
            assert_eq!(
                has("updates-check"),
                view.running.is_none() && view.check != CheckState::Checking,
                "{name}"
            );
            assert_eq!(has("updates-log"), !view.log.is_empty(), "{name}");
        }
    }
}

#[test]
fn every_state_draws_in_both_modes() {
    let dir = std::env::var("NIWOE_STORE_PREVIEW").ok();
    for (mode, config) in [("dark", ThemeConfig::default()), ("light", light())] {
        for (width, height) in SIZES {
            for (name, view) in states() {
                let root = tree(width, height, &view, &config);
                let viewport = niwoe_ui::PixelSize { width, height };
                let layout = niwoe_ui::compute_layout(root.as_ref(), viewport).unwrap();
                let mut pixmap = tiny_skia::Pixmap::new(width, height).unwrap();
                crate::control_center::frame::paint_card(
                    &mut pixmap.as_mut(),
                    width,
                    height,
                    &config,
                );
                let theme = crate::glass_kit::glass_theme(&config);
                niwoe_ui::render(
                    root.as_ref(),
                    &layout,
                    &mut pixmap.as_mut(),
                    &theme,
                    &|_| WidgetState::Idle,
                )
                .unwrap();
                if let Some(dir) = &dir {
                    pixmap
                        .save_png(format!("{dir}/updates-{name}-{mode}-{width}x{height}.png"))
                        .unwrap();
                }
            }
        }
    }
}
