//! niwoe-mime against the small probes in `tests/fixtures` (a user and a
//! system configuration, a data folder with shared-mime-info files and
//! desktop entries).

use std::path::{Path, PathBuf};

use niwoe_mime::{db, Associations, DesktopIndex, MimeDb, Origin, XdgDirs};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn dirs_with_config(config_home: PathBuf) -> XdgDirs {
    let f = fixtures();
    XdgDirs {
        config_home,
        config_dirs: vec![f.join("sysconfig")],
        data_home: f.join("user"),
        data_dirs: vec![f.join("data")],
        desktops: vec!["niri".into()],
        locales: vec!["de_DE".into(), "de".into()],
    }
}

fn dirs() -> XdgDirs {
    dirs_with_config(fixtures().join("config"))
}

#[test]
fn names_decide_when_they_are_clear() {
    let db = MimeDb::load(&dirs());
    assert_eq!(db.type_of_name("Bericht.PDF"), Some("application/pdf"));
    assert_eq!(
        db.type_of_name("a.tar.gz"),
        Some("application/x-compressed-tar")
    );
    assert_eq!(db.type_of_name("README"), Some("text/x-readme"));
    assert_eq!(db.type_of_name("probe.dat"), None, "two types tie");
    assert_eq!(db.type_of_name("noext"), None);
}

#[test]
fn content_decides_when_the_name_does_not() {
    let db = MimeDb::load(&dirs());
    assert_eq!(db.type_of("scan", b"%PDF-1.7\n%..."), "application/pdf");
    assert_eq!(db.type_of("bild", b"\x89PNG\r\n\x1a\n"), "image/png");
    assert_eq!(db.type_of("probe.dat", b"PROBEB"), "application/x-probe-b");
    assert_eq!(db.type_of("probe.dat", b"PROBEA"), "application/x-probe-a");
    assert_eq!(db.type_of("notiz", "Grüße\n".as_bytes()), db::TEXT_PLAIN);
    assert_eq!(db.type_of("blob", b"\0\x01\x02"), db::OCTET_STREAM);
    assert_eq!(db.type_of("leer", b""), db::ZERO_SIZE);
    // A clear name wins over the content.
    assert_eq!(db.type_of("a.txt", b"%PDF-1.7"), db::TEXT_PLAIN);
}

#[test]
fn files_on_disk() {
    let db = MimeDb::load(&dirs());
    let dir = scratch("files");
    std::fs::write(dir.join("ohne-endung"), b"%PDF-1.4 ...").unwrap();
    std::fs::write(dir.join("leer"), b"").unwrap();
    assert_eq!(db.type_of_path(&dir), db::DIRECTORY);
    assert_eq!(db.type_of_path(&dir.join("ohne-endung")), "application/pdf");
    assert_eq!(db.type_of_path(&dir.join("leer")), db::ZERO_SIZE);
    assert_eq!(db.type_of_path(&dir.join("fehlt")), db::OCTET_STREAM);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn aliases_parents_names_and_icons() {
    let db = MimeDb::load(&dirs());
    assert_eq!(db.unalias("application/x-pdf"), "application/pdf");
    assert!(db.is_a("application/x-shellscript", "text/plain"));
    assert!(db.is_a("application/x-shellscript", "application/x-executable"));
    assert!(db.is_a("text/x-csrc", "text/plain"), "implicit text/plain");
    assert!(db.is_a("application/x-compressed-tar", "application/gzip"));
    assert!(!db.is_a("inode/directory", db::OCTET_STREAM));
    assert_eq!(
        db.ancestors("application/x-compressed-tar"),
        [
            "application/x-compressed-tar",
            "application/gzip",
            db::OCTET_STREAM
        ]
    );
    assert_eq!(
        db.comment("application/x-pdf").as_deref(),
        Some("PDF-Dokument")
    );
    assert_eq!(db.comment("image/png"), None);
    assert_eq!(db.comment("../../etc/passwd"), None);
    assert_eq!(
        db.icon_names("application/zip"),
        [
            "application-zip",
            "package-x-generic",
            "application-x-generic"
        ]
    );
    assert_eq!(db.patterns("application/pdf"), ["*.pdf"]);
}

#[test]
fn the_desktop_index_hides_what_cannot_run() {
    let index = DesktopIndex::load(&dirs());
    let ids: Vec<&str> = index.apps().iter().map(|a| a.id.as_str()).collect();
    assert!(
        ids.contains(&"kde-okular.desktop"),
        "subfolder joins with -"
    );
    assert!(!ids.contains(&"hidden.desktop"));
    assert!(!ids.contains(&"missing.desktop"), "TryExec not found");
    assert!(!ids.contains(&"link.desktop"), "not an application");
    let papers = index.get("org.gnome.Papers.desktop").unwrap();
    assert_eq!(papers.name, "Dokumentenbetrachter");
    // The user's entry hides the system's with the same ID.
    assert_eq!(
        index.get("featherpad.desktop").unwrap().name,
        "FeatherPad (eigene Fassung)"
    );
    assert!(index.get("kde-okular.desktop").unwrap().no_display);
}

#[test]
fn defaults_follow_the_lookup_order() {
    let dirs = dirs();
    let (db, index, assoc) = load(&dirs);
    // The user's choice wins over the system's.
    assert_eq!(
        assoc.default_for("text/plain", &index),
        Some(("mousepad.desktop".into(), Origin::User))
    );
    // A default that is not installed is skipped.
    assert_eq!(
        assoc.default_for("application/pdf", &index),
        Some(("org.gnome.Papers.desktop".into(), Origin::System))
    );
    // From the data folder's list.
    assert_eq!(
        assoc.default_for("image/png", &index),
        Some(("org.gnome.Loupe.desktop".into(), Origin::System))
    );
    // No list names one: the first program that declares it.
    assert_eq!(
        assoc.default_for("image/jpeg", &index),
        Some(("org.gnome.Loupe.desktop".into(), Origin::Implicit))
    );
    // A C file has no default of its own; text/plain's applies.
    assert_eq!(
        assoc
            .default_with_parents("text/x-csrc", &db, &index)
            .unwrap()
            .0,
        "mousepad.desktop"
    );
    assert_eq!(assoc.default_for("video/mp4", &index), None);
}

#[test]
fn removed_associations_hide_programs_of_less_important_files() {
    let (db, index, assoc) = load(&dirs());
    let pdf = assoc.candidates("application/pdf", &db, &index);
    assert_eq!(pdf.exact, ["org.gnome.Papers.desktop"]);
    assert!(pdf.related.is_empty());
    // Programs for text/plain are offered for a shell script, below.
    let script = assoc.candidates("application/x-shellscript", &db, &index);
    assert!(script.exact.is_empty());
    assert_eq!(script.related, ["mousepad.desktop", "featherpad.desktop"]);
    let c = assoc.candidates("text/x-csrc", &db, &index);
    assert_eq!(c.exact, ["mousepad.desktop"]);
    assert_eq!(c.related, ["featherpad.desktop"]);
}

#[test]
fn setting_and_resetting_a_default_writes_the_users_file() {
    let config = scratch("config");
    let user_file = config.join("mimeapps.list");
    std::fs::write(
        &user_file,
        "# keep me\n[Added Associations]\napplication/pdf=x.desktop;\n",
    )
    .unwrap();
    let dirs = dirs_with_config(config.clone());

    niwoe_mime::set_default(&user_file, &["application/pdf"], "kde-okular.desktop").unwrap();
    let (_, index, assoc) = load(&dirs);
    assert_eq!(
        assoc.default_for("application/pdf", &index),
        Some(("kde-okular.desktop".into(), Origin::User))
    );
    let text = std::fs::read_to_string(&user_file).unwrap();
    assert!(text.starts_with("# keep me\n"));
    assert!(text.contains("application/pdf=kde-okular.desktop;x.desktop;\n"));

    niwoe_mime::reset_defaults(&user_file, &["application/pdf"]).unwrap();
    let (_, index, assoc) = load(&dirs);
    assert_eq!(
        assoc.default_for("application/pdf", &index),
        Some(("org.gnome.Papers.desktop".into(), Origin::System))
    );
    assert!(niwoe_mime::set_default(&user_file, &["kaputt"], "a.desktop").is_err());
    std::fs::remove_dir_all(config).unwrap();
}

#[test]
fn the_lookup_order_of_the_files() {
    let dirs = dirs();
    let f = fixtures();
    assert_eq!(
        dirs.mimeapps_files(),
        [
            f.join("config/niri-mimeapps.list"),
            f.join("config/mimeapps.list"),
            f.join("sysconfig/niri-mimeapps.list"),
            f.join("sysconfig/mimeapps.list"),
            f.join("user/applications/niri-mimeapps.list"),
            f.join("user/applications/mimeapps.list"),
            f.join("data/applications/niri-mimeapps.list"),
            f.join("data/applications/mimeapps.list"),
        ]
    );
}

/// The system's own database, where it is installed (shared-mime-info).
#[test]
fn the_installed_database_if_there_is_one() {
    if !Path::new("/usr/share/mime/globs2").exists() {
        return;
    }
    let db = MimeDb::load_from(&[PathBuf::from("/usr/share/mime")], &[]);
    assert_eq!(db.type_of_name("a.pdf"), Some("application/pdf"));
    assert_eq!(
        db.type_of("ohne", b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"),
        "image/png"
    );
    assert!(db.is_a("text/x-csrc", "text/plain"));
}

fn load(dirs: &XdgDirs) -> (MimeDb, DesktopIndex, Associations) {
    (
        MimeDb::load(dirs),
        DesktopIndex::load(dirs),
        Associations::load(dirs),
    )
}

fn scratch(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("niwoe-mime-{tag}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn the_desktop_specific_file_of_niwoe_counts_once_the_desktop_is_named() {
    // Under niri alone the session's file is not read.
    let (_, index, assoc) = load(&dirs());
    assert_eq!(
        assoc.default_for("image/jpeg", &index),
        Some(("org.gnome.Loupe.desktop".into(), Origin::Implicit))
    );
    let dirs = dirs().with_desktop("NIWOE");
    assert_eq!(dirs.desktops, ["niwoe", "niri"]);
    assert_eq!(
        dirs.clone().with_desktop("niwoe").desktops,
        ["niwoe", "niri"]
    );
    assert_eq!(
        dirs.mimeapps_files()[..3],
        [
            fixtures().join("config/niwoe-mimeapps.list"),
            fixtures().join("config/niri-mimeapps.list"),
            fixtures().join("config/mimeapps.list"),
        ]
    );
    let (_, index, assoc) = load(&dirs);
    assert_eq!(
        assoc.default_for("image/jpeg", &index),
        Some(("org.gnome.Loupe.desktop".into(), Origin::System))
    );
    // The user's own choice still wins over the session's preset.
    assert_eq!(
        assoc.default_for("text/plain", &index),
        Some(("mousepad.desktop".into(), Origin::User))
    );
    // The preset is the first system file's installed default.
    assert_eq!(
        assoc.preset_for("text/plain", &index).as_deref(),
        Some("org.gnome.Papers.desktop")
    );
    assert_eq!(assoc.preset_for("video/mp4", &index), None);
}

#[test]
fn listed_defaults_ask_who_is_installed_and_never_guess() {
    let (_, index, assoc) = load(&dirs());
    assert_eq!(
        assoc.listed_default("application/pdf", |id| id == "not-installed.desktop"),
        Some(("not-installed.desktop".into(), Origin::System))
    );
    assert_eq!(
        assoc.listed_default("application/pdf", |id| index.contains(id)),
        Some(("org.gnome.Papers.desktop".into(), Origin::System))
    );
    // image/jpeg is declared by Loupe but no list names a default.
    assert_eq!(assoc.listed_default("image/jpeg", |_| true), None);
    let papers = index.get("org.gnome.Papers.desktop").unwrap();
    assert_eq!(papers.generic_name.as_deref(), Some("Dokumente ansehen"));
    assert_eq!(index.get("mousepad.desktop").unwrap().generic_name, None);
}
