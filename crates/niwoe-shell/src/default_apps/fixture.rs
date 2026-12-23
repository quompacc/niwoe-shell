//! Pages for tests and previews: the programs of board 08 (Firefox,
//! Thunar, FeatherPad, Bildvorschau, mpv, Papers; no archive program; PDF chosen
//! by the user).
use super::snapshot::{all_types, Origin};
use super::{Assignment, DefaultAppCategory, PageState, Program, Snapshot, TypeEntry};

fn program(id: &str, name: &str, detail: &str) -> Program {
    Program {
        id: id.into(),
        name: name.into(),
        detail: detail.into(),
        icon: None,
    }
}

fn preset(programs: Vec<Program>) -> Assignment {
    let preset = programs.first().map(|p| p.id.clone());
    Assignment {
        programs,
        origin: Some(Origin::Preset),
        preset,
    }
}

/// The programs of `category` as on the board.
fn board_group(category: DefaultAppCategory) -> Assignment {
    let firefox = || program("firefox.desktop", "Firefox", "Webbrowser");
    let player = || program("org.niwoe.Player.desktop", "Medienspieler", "mpv");
    match category {
        DefaultAppCategory::WebBrowser | DefaultAppCategory::Email => preset(vec![firefox()]),
        DefaultAppCategory::FileManager => {
            preset(vec![program("thunar.desktop", "Thunar", "Dateiverwaltung")])
        }
        DefaultAppCategory::TextEditor => preset(vec![program(
            "featherpad.desktop",
            "FeatherPad",
            "Texteditor",
        )]),
        DefaultAppCategory::ImageViewer => preset(vec![program(
            "org.niwoe.Viewer.desktop",
            "Bildvorschau",
            "Bildbetrachter",
        )]),
        DefaultAppCategory::VideoPlayer | DefaultAppCategory::AudioPlayer => preset(vec![player()]),
        DefaultAppCategory::Pdf => Assignment {
            programs: vec![
                program("org.gnome.Papers.desktop", "Dokumentbetrachter", "Papers"),
                firefox(),
                program("libreoffice-draw.desktop", "LibreOffice Draw", "Zeichnen"),
            ],
            origin: Some(Origin::User),
            preset: Some("org.gnome.Papers.desktop".into()),
        },
        DefaultAppCategory::Archive => Assignment::default(),
    }
}

fn label(mime: &str) -> String {
    match mime {
        "image/png" => "PNG-Bild".into(),
        "image/jpeg" => "JPEG-Bild".into(),
        "application/pdf" => "PDF-Dokument".into(),
        "text/plain" => "Einfaches Textdokument".into(),
        "text/html" => "HTML-Dokument".into(),
        "inode/directory" => "Ordner".into(),
        "video/mp4" => "MPEG-4-Video".into(),
        "audio/mpeg" => "MP3-Audio".into(),
        "application/zip" => "Zip-Archiv".into(),
        other => other.into(),
    }
}

/// The page of board 08, at rest.
pub(crate) fn board() -> PageState {
    let groups: Vec<Assignment> = DefaultAppCategory::ALL
        .iter()
        .map(|c| board_group(*c))
        .collect();
    let types = all_types()
        .map(|(category, mime)| TypeEntry {
            mime,
            label: label(mime),
            category,
            assignment: board_group(category),
        })
        .collect();
    PageState {
        snapshot: Some(Snapshot::from_parts(groups, types)),
        ..PageState::default()
    }
}

/// The board's page with `count` text editors.
pub(crate) fn many_editors(count: usize) -> PageState {
    let mut page = board();
    let editors = Assignment {
        programs: (0..count)
            .map(|i| {
                program(
                    &format!("choice-{i:02}.desktop"),
                    &format!("Choice {i:02} with a long descriptive application name"),
                    "Texteditor",
                )
            })
            .collect(),
        origin: Some(Origin::User),
        preset: None,
    };
    if let Some(snapshot) = page.snapshot.as_mut() {
        let index = DefaultAppCategory::ALL
            .iter()
            .position(|c| *c == DefaultAppCategory::TextEditor)
            .unwrap_or(0);
        snapshot.groups[index] = editors;
    }
    page
}
