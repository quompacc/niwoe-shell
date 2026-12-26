//! The page "Datensicherung" in its states: what can be clicked on both
//! sizes. `NIWOE_SETTINGS_PREVIEW=dir` saves each, dark and light.

use super::*;
use crate::backup::{Kind, Note, Step, View, Work};
use niwoe_backup::places::{Kind as PlaceKind, Place};
use niwoe_backup::restic::Progress;
use niwoe_backup::{Failure, Record, Settings, Snapshot};

fn settings() -> Settings {
    Settings {
        exclude: vec!["/home/mara/Downloads".into(), "/home/mara/VMs".into()],
        ..Settings::new("/run/media/mara/Archiv/NIWOE-Sicherung/mara-pc".into())
    }
}

fn set_up(count: usize) -> View {
    View {
        loaded: true,
        settings: Some(settings()),
        record: Record {
            last_success: 1_797_942_509,
            ..Record::default()
        },
        snapshots: Some(Ok((0..count)
            .map(|i| Snapshot {
                id: format!("{i:08x}"),
                time: format!("2025-06-{:02}T13:05:00+02:00", 28 - i % 28),
                paths: vec!["/home/mara".into()],
            })
            .collect())),
        ..View::default()
    }
}

fn at(step: Step) -> View {
    View { step, ..set_up(14) }
}

fn place(kind: PlaceKind, name: &str, free: Option<u64>) -> Place {
    Place {
        kind,
        path: format!("/x/{name}").into(),
        name: name.into(),
        free,
        closed: false,
        detail: String::new(),
    }
}

/// What can be reached on both sizes; the page must scroll to it all.
fn ids(name: &str, view: &View, open: Option<&'static str>) -> Vec<&'static str> {
    let dir = std::env::var("NIWOE_SETTINGS_PREVIEW").ok();
    let mut found: Vec<Vec<&'static str>> = Vec::new();
    for (width, height) in [(1200u32, 820), (1040, 700)] {
        let width = width - niwoe_tokens::ControlCenter::DEFAULT.sidebar_width as u32;
        let size = (width, page_body_height(height));
        for (mode, config) in [
            ("dark", ThemeConfig::default()),
            ("light", super::shortcut_tests::light()),
        ] {
            let theme = settings_theme_from_config(&config);
            let page = BackupPage {
                size,
                form: FormView {
                    open,
                    ..FormView::default()
                },
                view,
                pal: &theme.palette,
            };
            let root = page.build();
            let viewport = niwoe_ui::PixelSize {
                width: size.0,
                height: size.1,
            };
            let layout = niwoe_ui::compute_layout(root.as_ref(), viewport).unwrap();
            let targets =
                crate::widget_traversal::reachable_targets(root.as_ref(), &layout, viewport);
            found.push(targets.into_iter().map(|(id, _)| id).collect());
            if let (Some(dir), true) = (&dir, width > 900) {
                super::about_tests::paint(root.as_ref(), size.0, size.1, &config)
                    .save_png(format!("{dir}/backup-{name}-{mode}.png"))
                    .unwrap();
            }
        }
    }
    for id in found
        .iter()
        .flatten()
        .filter(|id| id.starts_with("backup-"))
    {
        assert!(crate::widget_action::action_for_id(id).is_some(), "{id}");
    }
    found.swap_remove(0)
}

#[test]
fn before_it_is_set_up_there_are_two_ways_in() {
    let view = View {
        loaded: true,
        ..View::default()
    };
    assert_eq!(
        ids("aus", &view, None),
        ["backup-set-up", "backup-existing"]
    );
    assert!(ids("lesen", &View::default(), None).is_empty());
}

#[test]
fn every_place_can_be_chosen() {
    let mut view = at(Step::Places { existing: false });
    view.places = Some(vec![
        place(PlaceKind::Drive, "Archiv", Some(1_200_000_000_000)),
        place(PlaceKind::Share, "ablage (nas)", None),
        place(PlaceKind::Drive, "STICK", Some(11_000_000_000)),
    ]);
    assert_eq!(
        ids("ziel", &view, None),
        [
            "backup-home",
            "backup-place-0",
            "backup-place-2",
            "backup-place-1",
            "backup-network",
            "backup-other"
        ]
    );
    view.places = Some(Vec::new());
    assert!(ids("ziel-leer", &view, None).contains(&"backup-search"));
    view.work = Some(work(Kind::Checking, 0, 0));
    assert!(ids("ziel-prueft", &view, None).is_empty());
}

#[test]
fn a_change_says_what_happens_to_the_backup_so_far() {
    use niwoe_backup::found::Found;
    let found = |name: &str, last| Found {
        path: format!("/run/media/mara/Archiv/NIWOE-Sicherung/{name}").into(),
        name: name.into(),
        last,
    };
    let two = Step::Which {
        found: vec![
            found("mara-laptop", Some(1_790_000_000)),
            found("mara-pc", Some(1_797_942_509)),
        ],
        new: Some("/run/media/mara/Archiv/NIWOE-Sicherung/mara-pc 2".into()),
    };
    // The one in use has nothing to click.
    assert_eq!(
        ids("welche", &at(two.clone()), None),
        ["backup-home", "backup-take-0", "backup-new"]
    );
    let mut busy = at(two);
    busy.work = Some(work(Kind::Checking, 0, 0));
    assert!(ids("welche-prueft", &busy, None).is_empty());
    let new = Step::Which {
        found: Vec::new(),
        new: Some("/run/media/mara/STICK/NIWOE-Sicherung/mara-pc".into()),
    };
    assert_eq!(
        ids("wechseln", &at(new), None),
        ["backup-home", "backup-new"]
    );
}

fn work(kind: Kind, done: u64, total: u64) -> Work {
    Work {
        kind,
        progress: Progress {
            fraction: if total > 0 {
                done as f32 / total as f32
            } else {
                0.0
            },
            done,
            total,
        },
        stopping: false,
    }
}

#[test]
fn a_new_key_is_shown_and_an_old_one_is_hidden_while_typed() {
    let key = Step::Key {
        target: "/x".into(),
        key: "ahkm-7432-pqrs-wxyz-2938-bcde".into(),
    };
    assert_eq!(
        ids("schluessel", &at(key), None),
        [
            "backup-key-copy",
            "backup-key-print",
            "backup-home",
            "backup-start"
        ]
    );
    let typed = Step::Unlock {
        target: "/x".into(),
        typed: "geheim".into(),
        failed: Some(Failure::WrongKey),
    };
    assert_eq!(
        ids("vorhanden", &at(typed), None),
        ["backup-paste", "backup-home", "backup-unlock"]
    );
}

#[test]
fn the_start_shows_state_and_settings_in_every_language() {
    for language in niwoe_i18n::Language::ALL {
        niwoe_i18n::with_language(language, || {
            let good = ids(&format!("gut-{}", language.code()), &set_up(14), None);
            for id in [
                "backup-now",
                "backup-restore",
                "backup-set-up",
                LIST_BACKUP_EVERY,
                "backup-folders",
                "backup-key-show",
                "backup-off",
                LIST_BACKUP_DAYS,
                LIST_BACKUP_WEEKS,
                LIST_BACKUP_MONTHS,
            ] {
                assert!(good.contains(&id), "{id}");
            }
        });
    }
    let open = ids("tage", &set_up(14), Some(LIST_BACKUP_DAYS));
    assert!(open.contains(&"backup-days-30"));
    let mut view = set_up(14);
    view.key = Some("ahkm-7432-pqrs-wxyz-2938-bcde".into());
    assert!(ids("schluessel-zeigen", &view, None).contains(&"backup-key-hide"));
}

#[test]
fn a_run_can_be_stopped_and_a_failure_tried_again() {
    let mut view = set_up(14);
    view.record.last_success = 0;
    view.work = Some(work(Kind::BackingUp, 52_000_000_000, 84_000_000_000));
    let running = ids("laeuft", &view, None);
    assert_eq!(running[0], "backup-stop");
    assert!(!running.contains(&"backup-now") && !running.contains(&"backup-set-up"));
    view.work.as_mut().unwrap().stopping = true;
    assert!(!ids("haelt-an", &view, None).contains(&"backup-stop"));

    let mut view = set_up(0);
    view.record.failure = Failure::Missing.code().into();
    view.snapshots = Some(Err(Failure::Missing));
    let failed = ids("fehler", &view, None);
    assert_eq!(failed[0], "backup-now");
    assert!(!failed.contains(&"backup-restore"));
}

#[test]
fn every_backup_can_be_opened_and_folders_go_back_in() {
    let mut view = at(Step::Restore);
    let list = ids("zurueck", &view, None);
    assert_eq!(list.len(), 1 + 14 * 2);
    assert!(list.contains(&"backup-browse-13") && list.contains(&"backup-all-13"));
    view.showing = true;
    view.note = Some(Note::Restored("/home/mara/Wiederhergestellt/x".into()));
    let list = ids("zurueck-offen", &view, None);
    assert!(list.contains(&"backup-browse-end") && list.contains(&"backup-restored-open"));
    // More than there are ids for: the newest stay reachable.
    let many = View {
        step: Step::Restore,
        ..set_up(200)
    };
    assert!(ids("viele", &many, None).contains(&"backup-all-79"));
    assert_eq!(
        ids("ordner", &at(Step::Folders), None),
        [
            "backup-home",
            "backup-folder-add",
            "backup-folder-drop-0",
            "backup-folder-drop-1"
        ]
    );
}
