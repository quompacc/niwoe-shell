//! The page's reads and writes against a small XDG tree in a scratch
//! folder: the session's presets (the repo's file), installed programs
//! and the user's own `mimeapps.list`.
use super::*;
use crate::default_apps::{Origin as PageOrigin, Snapshot};
use std::path::{Path, PathBuf};

struct Tree {
    root: PathBuf,
    dirs: XdgDirs,
}

impl Tree {
    fn new(tag: &str) -> Self {
        let root = std::env::temp_dir().join(format!(
            "niwoe-default-apps-{tag}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let apps = root.join("data/applications");
        std::fs::create_dir_all(&apps).unwrap();
        std::fs::create_dir_all(root.join("config")).unwrap();
        std::fs::create_dir_all(root.join("etc")).unwrap();
        std::fs::write(
            root.join("etc/niwoe-mimeapps.list"),
            include_str!("../../../../../system/xdg/niwoe-mimeapps.list"),
        )
        .unwrap();
        let app = |id: &str, name: &str, extra: &str, mimes: &str| {
            std::fs::write(
                apps.join(id),
                format!("[Desktop Entry]\nType=Application\nName={name}\n{extra}Exec=true %U\nMimeType={mimes}\n"),
            )
            .unwrap();
        };
        app(
            "firefox.desktop",
            "Firefox",
            "GenericName[de]=Webbrowser\n",
            "text/html;x-scheme-handler/http;x-scheme-handler/https;application/pdf;",
        );
        app(
            "org.gnome.Papers.desktop",
            "Dokumentbetrachter",
            "GenericName=Papers\n",
            "application/pdf;",
        );
        app(
            "libreoffice-draw.desktop",
            "LibreOffice Draw",
            "GenericName[de]=Zeichnen\n",
            "application/pdf;",
        );
        app(
            "handler.desktop",
            "Handler",
            "NoDisplay=true\n",
            "application/pdf;",
        );
        app("mpv.desktop", "mpv", "", "video/mp4;audio/mpeg;");
        app(
            "org.niwoe.Player.desktop",
            "Medienspieler",
            "",
            "video/mp4;audio/mpeg;audio/flac;",
        );
        let dirs = XdgDirs {
            config_home: root.join("config"),
            config_dirs: vec![root.join("etc")],
            data_home: root.join("home-data"),
            data_dirs: vec![root.join("data")],
            desktops: vec!["niri".into()],
            locales: vec!["de".into()],
        }
        .with_desktop(crate::default_apps::SESSION_DESKTOP);
        Self { root, dirs }
    }

    fn user_file(&self) -> PathBuf {
        self.dirs.user_mimeapps()
    }

    fn apply(&self, request: ChangeRequest) -> (ChangeOutcome, Snapshot) {
        let db = MimeDb::load(&self.dirs);
        let apps = DesktopIndex::load(&self.dirs);
        let outcome = apply(&self.dirs, &db, &apps, request);
        (outcome, Snapshot::load(&self.dirs))
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

#[test]
fn presets_show_as_niwoes_and_a_missing_program_as_none() {
    let tree = Tree::new("presets");
    let snapshot = Snapshot::load(&tree.dirs);
    let web = snapshot.group(DefaultAppCategory::WebBrowser).unwrap();
    assert_eq!(web.current().unwrap().name, "Firefox");
    assert_eq!(web.origin, Some(PageOrigin::Preset));
    // Archives have no preset and no program: the page says "fehlt".
    let archive = snapshot.group(DefaultAppCategory::Archive).unwrap();
    assert!(archive.current().is_none() && archive.programs.is_empty());
    // The preset is not installed: no program for text.
    assert!(snapshot
        .group(DefaultAppCategory::TextEditor)
        .unwrap()
        .current()
        .is_none());
    // The candidates: current first, hidden handlers left out.
    let pdf = snapshot.group(DefaultAppCategory::Pdf).unwrap();
    let ids: Vec<&str> = pdf.programs.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "org.gnome.Papers.desktop",
            "firefox.desktop",
            "libreoffice-draw.desktop"
        ]
    );
    // The single types know their category and name.
    let png = snapshot
        .types
        .iter()
        .find(|t| t.mime == "video/mp4")
        .unwrap();
    assert_eq!(png.category, DefaultAppCategory::VideoPlayer);
    assert_eq!(png.label, "video/mp4", "no shared-mime-info in the tree");
    assert_eq!(
        png.assignment.current().unwrap().id,
        "org.niwoe.Player.desktop"
    );
}

#[test]
fn a_pick_is_written_for_the_whole_category_and_shows_as_the_users() {
    let tree = Tree::new("pick");
    std::fs::write(
        tree.user_file(),
        "# mine\n[Default Applications]\nimage/x-own=own.desktop;\n",
    )
    .unwrap();
    let (outcome, snapshot) = tree.apply(ChangeRequest::Pick {
        subject: Subject::Group(DefaultAppCategory::Pdf),
        id: "libreoffice-draw.desktop".into(),
    });
    assert_eq!(outcome, ChangeOutcome::Saved);
    let pdf = snapshot.group(DefaultAppCategory::Pdf).unwrap();
    assert_eq!(pdf.current().unwrap().id, "libreoffice-draw.desktop");
    assert_eq!(pdf.origin, Some(PageOrigin::User));
    assert_eq!(pdf.preset.as_deref(), Some("org.gnome.Papers.desktop"));
    let text = read(&tree.user_file());
    assert!(text.starts_with("# mine\n"));
    assert!(text.contains("image/x-own=own.desktop;"));

    // A single type changes only itself.
    let index = snapshot
        .types
        .iter()
        .position(|t| t.mime == "audio/mpeg")
        .unwrap();
    let (outcome, snapshot) = tree.apply(ChangeRequest::Pick {
        subject: Subject::Type(index),
        id: "mpv.desktop".into(),
    });
    assert_eq!(outcome, ChangeOutcome::Saved);
    assert_eq!(
        snapshot.types[index].assignment.origin,
        Some(PageOrigin::User)
    );
    let flac = snapshot
        .types
        .iter()
        .find(|t| t.mime == "audio/flac")
        .unwrap();
    assert_eq!(flac.assignment.origin, Some(PageOrigin::Preset));
}

#[test]
fn a_program_that_is_not_offered_is_never_written() {
    let tree = Tree::new("invalid");
    for id in ["gone.desktop", "mpv.desktop"] {
        let (outcome, _) = tree.apply(ChangeRequest::Pick {
            subject: Subject::Group(DefaultAppCategory::Pdf),
            id: id.into(),
        });
        assert_eq!(outcome, ChangeOutcome::Failed, "{id}");
    }
    assert!(!tree.user_file().exists());
}

#[test]
fn reset_removes_only_the_users_entries_of_the_pages_types() {
    let tree = Tree::new("reset");
    std::fs::write(
        tree.user_file(),
        "[Default Applications]\nx-scheme-handler/https=libreoffice-draw.desktop;\nimage/x-own=own.desktop;\n\n[Added Associations]\napplication/pdf=firefox.desktop;\n",
    )
    .unwrap();
    let before = Snapshot::load(&tree.dirs);
    let web = before.group(DefaultAppCategory::WebBrowser).unwrap();
    assert_eq!(web.origin, Some(PageOrigin::User));
    let (outcome, after) = tree.apply(ChangeRequest::Reset);
    assert_eq!(outcome, ChangeOutcome::Reset);
    let web = after.group(DefaultAppCategory::WebBrowser).unwrap();
    assert_eq!(web.current().unwrap().id, "firefox.desktop");
    assert_eq!(web.origin, Some(PageOrigin::Preset));
    let text = read(&tree.user_file());
    assert!(text.contains("image/x-own=own.desktop;"));
    assert!(text.contains("application/pdf=firefox.desktop;"));
    assert!(!text.contains("x-scheme-handler/https"));
}

#[test]
fn messages_follow_the_outcome_and_finish_clears_busy() {
    let mut ui = UiState::default();
    ui.start(true);
    assert!(ui.busy);
    ui.finish(Some(&ChangeOutcome::Failed));
    assert!(!ui.busy);
    assert!(ui.message.contains("nicht vollständig"));
    ui.start(false);
    ui.finish(Some(&ChangeOutcome::Reset));
    assert!(ui.message.contains("Vorgaben von NIWOE"));
    ui.finish(Some(&ChangeOutcome::Saved));
    assert!(ui.message.is_empty());
    ui.fail();
    assert!(!ui.busy && !ui.message.is_empty());
}
