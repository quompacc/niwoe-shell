use std::os::unix::fs::PermissionsExt;
use std::sync::LazyLock;

use super::*;

fn raw(name: &str, data: &str) -> Vec<u8> {
    format!(
        "From: a@example.org\r\nMIME-Version: 1.0\r\n\
         Content-Type: multipart/mixed; boundary=b\r\n\r\n--b\r\n\
         Content-Type: text/plain\r\n\r\nHallo\r\n--b\r\n\
         Content-Type: application/pdf\r\n\
         Content-Disposition: attachment; filename=\"{name}\"\r\n\r\n{data}\r\n--b--\r\n"
    )
    .into_bytes()
}

fn part(raw: &[u8]) -> u32 {
    mime::parse_body(raw).attachments[0].index
}

fn mode(path: &Path) -> u32 {
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

/// A computer that knows a few types; the tests must not need more.
static KINDS: LazyLock<MimeDb> = LazyLock::new(|| {
    let dir = tempfile("kinds");
    let text = "50:application/pdf:*.pdf\n50:image/png:*.png\n50:image/svg+xml:*.svg\n\
                50:application/x-shellscript:*.sh\n50:text/html:*.html\n50:application/zip:*.zip\n\
                50:application/x-desktop:*.desktop\n";
    std::fs::write(dir.join("globs2"), text).unwrap();
    let kinds = MimeDb::load_from(std::slice::from_ref(&dir), &[]);
    std::fs::remove_dir_all(dir).unwrap();
    kinds
});

#[test]
fn a_file_is_kept_where_the_user_wants_it() {
    let dir = tempfile("keep");
    let raw = raw("../weg.pdf", "ABC");
    let to = dir.join("anders.pdf");
    let goal = Goal::Keep(to.clone());
    assert_eq!(take(&raw, (1, part(&raw)), goal, None, &KINDS), Taken::Kept);
    assert_eq!(std::fs::read(&to).unwrap(), b"ABC");
    assert_eq!(mode(&to), 0o600);
    // No such folder can be made, and no such part is there.
    let goal = Goal::Keep(to.join("in/a/file"));
    assert_eq!(
        take(&raw, (1, part(&raw)), goal, None, &KINDS),
        Taken::NoRoom
    );
    assert_eq!(
        take(&raw, (1, 99), Goal::Show, Some(&dir), &KINDS),
        Taken::Away
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_file_to_look_at_lies_where_only_the_user_comes() {
    let dir = tempfile("show");
    let raw = raw("../../.bild.png", "ABC");
    let there = dir.join("in/7-").to_string_lossy().into_owned() + &part(&raw).to_string();
    let path = Path::new(&there).join("bild.png");
    // A second time, too: the first one cannot be written to.
    for _ in 0..2 {
        let taken = take(
            &raw,
            (7, part(&raw)),
            Goal::Show,
            Some(&dir.join("in")),
            &KINDS,
        );
        assert_eq!(taken, Taken::Shown(path.clone()));
    }
    assert_eq!((mode(&path), mode(&dir.join("in"))), (0o400, 0o700));
    assert_eq!(
        take(&raw, (7, part(&raw)), Goal::Show, None, &KINDS),
        Taken::NoRoom
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn what_could_do_harm_is_only_kept() {
    // Whatever the mail says it is: the name counts.
    for name in [
        "a.sh",
        "a.desktop",
        "a.html",
        "a.svg",
        "a.docm",
        "a.zip",
        "a.AppImage",
    ] {
        let raw = raw(name, "#!/bin/sh");
        let taken = take(&raw, (3, part(&raw)), Goal::Show, None, &KINDS);
        assert_eq!(taken, Taken::OnlyKept(3, part(&raw), name.into()));
    }
    // Without any types nothing is opened.
    let raw = raw("a.pdf", "ABC");
    let none = MimeDb::load_from(&[], &[]);
    let taken = take(&raw, (3, part(&raw)), Goal::Show, None, &none);
    assert_eq!(taken, Taken::OnlyKept(3, part(&raw), "a.pdf".into()));
    for kind in ["application/pdf", "image/jpeg", "text/plain", "video/mp4"] {
        assert!(is_shown(kind), "{kind}");
    }
    for kind in [
        "application/x-executable",
        "text/html",
        "image/svg+xml-compressed",
        "",
        "text/x-python",
    ] {
        assert!(!is_shown(kind), "{kind}");
    }
}

fn tempfile(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("niwoe-mail-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_file_is_shown_with_the_name_it_is_kept_under() {
    let (_dir, mut store) = crate::store::tests::store();
    let (id, inbox, _) = crate::store::tests::account(&mut store, 1);
    let mail = crate::store::tests::message(7, 100);
    store.save_messages(id, inbox, &[mail]).unwrap();
    let row = store.message_id_by_uid(inbox, 7).unwrap().unwrap();
    let row = store.message(row).unwrap().unwrap();
    let read = crate::desk::reading(&row, &raw("../../boot.png", "ABC"), None);
    assert_eq!(read.attachments[0].name, "boot.png");
}

#[test]
fn lists_of_addresses_and_macros_are_not_opened() {
    for kind in [
        "audio/x-mpegurl",
        "audio/x-scpls",
        "audio/mpegurl",
        "video/x-ms-asx",
    ] {
        assert!(!is_shown(kind), "{kind}");
    }
    assert!(is_shown("audio/mpeg") && is_shown("video/mp4"));
    let plain = b"PK\x03\x04mimetypeapplication/vnd.oasis.opendocument.text content.xml";
    assert!(!has_macros(plain));
    let with = [&plain[..], b"Basic/Standard/Module1.xml"].concat();
    assert!(has_macros(&with));
}
