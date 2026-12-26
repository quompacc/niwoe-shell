use std::path::{Path, PathBuf};

use super::*;
use crate::files::filter::Filter;
use crate::ui::confirm::{CANCEL, KEEP};
use crate::ui::dialog::tests::{entry, previews};
use crate::ui::hold::Fix;
use crate::ui::layout::Target;

/// A folder of its own with "Anleitung.pdf" and "Archiv/" in it.
fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("niwoe-save-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("Archiv")).unwrap();
    std::fs::write(dir.join("Anleitung.pdf"), b"%PDF").unwrap();
    dir
}

fn options(name: &str) -> Options {
    Options {
        current_name: Some(name.into()),
        filters: vec![
            Filter::new("PDF-Dokument", [(0, "*.pdf".into())]),
            Filter::new("Text", [(0, "*.txt".into())]),
        ],
        ..Options::default()
    }
}

/// A save dialog in `dir`, listed.
fn saving(dir: &Path, options: &Options, many: bool) -> Dialog {
    let mut d = Dialog::new("Datei speichern".into(), options, "/home/ed".into());
    d.browser.dir = dir.to_path_buf();
    d.for_saving(options, many);
    let g = d.browser.start();
    d.browser.receive(
        g,
        vec![
            entry("Archiv", true, 0, 0),
            entry("Anleitung.pdf", false, 2_100_000, 1),
        ],
        true,
        None,
    );
    d.resize(1200, 820);
    d
}

fn none() -> Mods {
    Mods::default()
}

#[test]
fn the_name_starts_chosen_without_its_extension() {
    let dir = folder("name");
    let d = saving(&dir, &options("Bericht.pdf"), false);
    assert_eq!(d.name.text, "Bericht.pdf");
    assert_eq!(d.name.selection(), (0, 7));
    assert!(d.name_focus);
    assert_eq!(d.texts.filter, "PDF-Dokument (.pdf)");
    assert_eq!(d.texts.accept, "Speichern");
    assert!(d.texts.accept_on);
    let t = d.texts.target.as_ref().unwrap();
    assert_eq!(t.caps, "SPEICHERN IN");
    assert_eq!(t.rows[0], ("Inhalt", "1 Ordner, 1 Datei".into(), None));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_type_changes_the_extension_until_the_user_does() {
    let dir = folder("type");
    let mut d = saving(&dir, &options("Bericht.pdf"), false);
    d.activate(Target::Menu(1));
    assert_eq!(d.name.text, "Bericht.txt");
    d.name.select(8, 11);
    d.key(Key::Char('m'), none(), "md");
    assert_eq!(d.name.text, "Bericht.md");
    assert!(d.own_extension);
    d.activate(Target::Menu(0));
    assert_eq!(d.name.text, "Bericht.md", "the user's extension stays");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_bad_name_shows_a_fix_and_turns_the_button_off() {
    let dir = folder("bad");
    let mut d = saving(&dir, &options("Bericht.pdf"), false);
    d.name.select(0, 0);
    d.key(Key::Char('/'), none(), "/");
    assert_eq!(d.name.text, "/Bericht.pdf");
    assert!(!d.texts.accept_on);
    assert!(d.texts.note.contains("kein „/“"));
    assert!(d.fix_rect.w > 0.0);
    assert_eq!(d.key(Key::Enter, none(), ""), Action::Redraw);
    d.activate(Target::Suggest);
    assert_eq!(d.name.text, "-Bericht.pdf");
    assert!(d.texts.accept_on);
    d.name.set("");
    d.relayout();
    assert_eq!(d.texts.note, "Gib einen Namen ein.");
    assert!(!d.texts.accept_on);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_new_name_answers_and_an_old_one_asks_first() {
    let dir = folder("ask");
    let mut d = saving(&dir, &options("Neu.pdf"), false);
    match d.key(Key::Enter, none(), "") {
        Action::Answer(Answer::Files { uris }) => {
            assert_eq!(uris, [uri::from_path(&dir.join("Neu.pdf"))]);
        }
        other => panic!("{other:?}"),
    }
    let mut d = saving(&dir, &options("Anleitung.pdf"), false);
    assert_eq!(d.key(Key::Enter, none(), ""), Action::Redraw);
    let c = d.confirm.as_ref().expect("asks");
    assert_eq!(c.focus, KEEP);
    assert!(c.text.contains("2,1 MB"));
    assert_eq!(d.hit(1.0, 1.0), Target::None, "only the question answers");
    assert_eq!(d.key(Key::Escape, none(), ""), Action::Redraw);
    assert!(d.confirm.is_none() && d.name_focus);
    d.key(Key::Enter, none(), "");
    d.key(Key::Left, none(), "");
    assert_eq!(d.confirm.as_ref().unwrap().focus, CANCEL);
    d.key(Key::Right, none(), "");
    match d.key(Key::Enter, none(), "") {
        Action::Answer(Answer::Files { uris }) => {
            assert_eq!(uris, [uri::from_path(&dir.join("Anleitung (2).pdf"))]);
        }
        other => panic!("{other:?}"),
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_folder_is_made_and_entered() {
    let dir = folder("mkdir");
    let mut d = saving(&dir, &options("a.pdf"), false);
    d.activate(Target::NewFolder);
    assert_eq!(d.new_folder.as_ref().unwrap().text, "Neuer Ordner");
    assert!(d.content.lead.h > 0.0);
    d.key(Key::Char('f'), none(), "Fotos");
    assert!(matches!(d.key(Key::Enter, none(), ""), Action::List(_)));
    assert!(dir.join("Fotos").is_dir());
    assert_eq!(d.browser.dir, dir.join("Fotos"));
    assert!(d.new_folder.is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn several_files_are_marked_and_asked_about() {
    let dir = folder("many");
    let mut o = options("");
    o.files = vec![b"Anleitung.pdf".to_vec(), b"Neu.txt".to_vec()];
    let mut d = saving(&dir, &o, true);
    assert!(d.browser.folders_only);
    let t = d.texts.target.as_ref().unwrap();
    assert_eq!(
        t.files,
        [
            ("Anleitung.pdf".to_owned(), true),
            ("Neu.txt".to_owned(), false)
        ]
    );
    d.activate(Target::Accept);
    let c = d.confirm.as_ref().expect("asks");
    assert_eq!(c.title, "Datei ersetzen?");
    match d.confirm_choose(KEEP) {
        Action::Answer(Answer::Files { uris }) => {
            assert_eq!(uris[0], uri::from_path(&dir.join("Anleitung (2).pdf")));
            assert_eq!(uris[1], uri::from_path(&dir.join("Neu.txt")));
        }
        other => panic!("{other:?}"),
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn choosing_a_folder_names_it_on_the_button() {
    let dir = folder("pick");
    let o = Options {
        directory: true,
        ..Options::default()
    };
    let mut d = Dialog::new("Ordner wählen".into(), &o, "/home/ed".into());
    d.browser.dir = dir.clone();
    let g = d.browser.start();
    d.browser
        .receive(g, vec![entry("Archiv", true, 0, 0)], true, None);
    d.resize(1200, 820);
    let open = dir.file_name().unwrap().to_string_lossy().into_owned();
    assert_eq!(d.texts.accept, format!("„{open}“ wählen"));
    d.browser.click(0, false, false);
    d.after_choice();
    assert_eq!(d.texts.accept, "„Archiv“ wählen");
    let t = d.texts.target.as_ref().unwrap();
    assert_eq!(t.caps, "GEWÄHLT");
    assert!(t
        .rows
        .iter()
        .any(|r| r.0 == "Schreibrecht" && r.2 == Some(true)));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_read_only_folder_offers_home() {
    // root may write everywhere (access(2) ignores the mode bits for it,
    // as in the CI container); a read-only folder cannot be shown there.
    // SAFETY: geteuid has no preconditions.
    if unsafe { libc::geteuid() } == 0 {
        eprintln!("skipped: root writes into read-only folders");
        return;
    }
    use std::os::unix::fs::PermissionsExt;
    let o = options("a.pdf");
    let locked = folder("schreibgeschuetzt");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o555)).unwrap();
    let d = saving(&locked, &o, false);
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    let _ = std::fs::remove_dir_all(&locked);
    let trouble = d.trouble.as_ref().expect("read only");
    assert!(trouble.text.contains("schreibgeschützt"));
    assert!(!d.texts.accept_on);
    assert_eq!(trouble.fix.as_ref().unwrap().0, "Persönlicher Ordner");
    // No "Neuer Ordner" where none can be made.
    assert_eq!(d.layout.new_folder.w, 0.0);
    let mut d = d;
    assert_eq!(d.start_new_folder(), Action::None);
    let dir = folder("frei");
    let free = saving(&dir, &o, false);
    assert!(free.layout.new_folder.w > 0.0);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_gone_folder_offers_to_try_again() {
    let mut d = saving(Path::new("/run/media/ed/STICK"), &options("a.pdf"), false);
    let g = d.browser.reload();
    d.browser
        .receive(g, Vec::new(), true, Some(crate::files::Failure::Gone));
    d.relayout();
    let hold = d.hold.as_ref().expect("gone");
    assert_eq!(hold.buttons[0].1, Fix::Retry);
    // The free room of a folder that is gone is not shown any more.
    assert_eq!(d.space.as_ref().and_then(|s| s.free), None);
    let r = hold.rects[0];
    let at = ((r.x + 2.0) as f64, (r.y + 2.0) as f64);
    assert_eq!(d.hit(at.0, at.1), Target::Fix(0));
}

#[test]
fn preview_saving() {
    let dir = folder("preview");
    previews("speichern", || {
        saving(&dir, &options("Bedienungsanleitung KM 300.pdf"), false)
    });
    previews("ueberschreiben", || {
        let mut d = saving(&dir, &options("Anleitung.pdf"), false);
        d.key(Key::Enter, none(), "");
        d
    });
    previews("ungueltig", || {
        let mut d = saving(&dir, &options("Bericht/Entwurf.odt"), false);
        d.name_focus = true;
        d
    });
    previews("neuer-ordner", || {
        let mut d = saving(&dir, &options("a.pdf"), false);
        d.activate(Target::NewFolder);
        d
    });
    previews("mehrere", || {
        let mut o = options("");
        o.files = vec![b"Anleitung.pdf".to_vec(), b"Neu.txt".to_vec()];
        saving(&dir, &o, true)
    });
    previews("ordner-waehlen", || {
        let o = Options {
            directory: true,
            ..Options::default()
        };
        let mut d = Dialog::new("Speicherort wählen".into(), &o, "/home/ed".into());
        d.browser.dir = dir.clone();
        let g = d.browser.start();
        d.browser
            .receive(g, vec![entry("Archiv", true, 0, 0)], true, None);
        d.resize(1200, 820);
        d.browser.click(0, false, false);
        d.after_choice();
        d
    });
    previews("stick-weg", || {
        let mut d = saving(Path::new("/run/media/ed/STICK"), &options("a.pdf"), false);
        let g = d.browser.reload();
        d.browser
            .receive(g, Vec::new(), true, Some(crate::files::Failure::Gone));
        d.relayout();
        d
    });
    previews("kein-zugriff", || {
        let mut d = saving(Path::new("/root"), &options("a.pdf"), false);
        let g = d.browser.reload();
        d.browser
            .receive(g, Vec::new(), true, Some(crate::files::Failure::Denied));
        d.relayout();
        d
    });
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_empty_folder_still_takes_the_file() {
    let dir = folder("empty");
    let mut d = saving(&dir, &options("a.pdf"), false);
    let g = d.browser.reload();
    d.browser.receive(g, Vec::new(), true, None);
    d.relayout();
    assert!(d.hold.is_some());
    assert!(d.texts.accept_on);
    assert!(matches!(d.key(Key::Enter, none(), ""), Action::Answer(_)));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_type_takes_back_the_proposed_extension() {
    let dir = folder("back");
    let mut o = options("Seite.html");
    o.filters = vec![
        Filter::new(
            "Web",
            [
                (0, "*.[hH][tT][mM]".into()),
                (0, "*.[hH][tT][mM][lL]".into()),
            ],
        ),
        Filter::new("Text", [(0, "*.[tT][xX][tT]".into())]),
    ];
    let mut d = saving(&dir, &o, false);
    assert!(!d.own_extension);
    assert_eq!(d.texts.filter, "Web (.html)");
    d.activate(Target::Menu(1));
    assert_eq!(d.name.text, "Seite.txt");
    d.activate(Target::Menu(0));
    assert_eq!(d.name.text, "Seite.html");
    let _ = std::fs::remove_dir_all(dir);
}
