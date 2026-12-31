use super::*;

#[test]
fn category_metadata_matches_per_variant() {
    for cat in DefaultAppCategory::ALL {
        assert!(!cat.label().is_empty(), "label missing for {:?}", cat);
        assert!(
            !cat.representative_mime().is_empty(),
            "representative mime missing for {:?}",
            cat
        );
        assert!(
            cat.all_mimes()
                .iter()
                .any(|m| *m == cat.representative_mime()),
            "all_mimes must include representative_mime for {:?}",
            cat
        );
        assert!(
            !cat.preferred_desktop_ids().is_empty(),
            "preferred desktop ids missing for {:?}",
            cat
        );
    }
}

#[test]
fn installed_default_prefers_the_users_choice_when_installed() {
    let app = |id: &str| {
        let raw = format!("[Desktop Entry]\nType=Application\nName={id}\nExec={id}\n");
        let mut app = niwoe_app_catalog::DesktopApp::parse(&raw).unwrap();
        app.desktop_id = format!("{id}.desktop");
        app
    };
    let apps = [app("chromium"), app("firefox"), app("thunar")];
    let web = DefaultAppCategory::WebBrowser;
    let id = |app: Option<&niwoe_app_catalog::DesktopApp>| app.map(|a| a.desktop_id.clone());
    assert_eq!(
        id(pick_installed(Some("chromium.desktop"), web, &apps)).as_deref(),
        Some("chromium.desktop")
    );
    // A default that is not installed falls back to the preference list.
    assert_eq!(
        id(pick_installed(Some("brave.desktop"), web, &apps)).as_deref(),
        Some("firefox.desktop")
    );
    assert_eq!(
        id(pick_installed(None, DefaultAppCategory::FileManager, &apps)).as_deref(),
        Some("thunar.desktop")
    );
    assert!(pick_installed(None, DefaultAppCategory::Pdf, &apps).is_none());
}

#[test]
fn every_type_belongs_to_one_category_and_the_store_is_named() {
    let all: Vec<&str> = snapshot::all_types().map(|(_, mime)| mime).collect();
    let unique: std::collections::BTreeSet<&str> = all.iter().copied().collect();
    assert_eq!(all.len(), unique.len(), "a type in two categories");
    for category in DefaultAppCategory::ALL {
        assert!(category.store_link().contains("Im Store"));
        assert!(!category.store_query().is_empty());
    }
    // A single type writes only itself; a category all of its types.
    let png = all.iter().position(|m| *m == "image/png").unwrap();
    assert_eq!(Subject::Type(png).mimes(), ["image/png"]);
    assert_eq!(
        Subject::Group(DefaultAppCategory::Pdf).mimes(),
        ["application/pdf"]
    );
    assert!(Subject::Type(all.len()).mimes().is_empty());
}

/// The session's presets in `system/xdg/niwoe-mimeapps.list` (installed
/// as `/etc/xdg/niwoe-mimeapps.list`): every type of a category names the
/// same program, the placeholders as decided, archives none.
#[test]
fn the_session_presets_cover_every_category_but_archives() {
    let text = include_str!("../../../../system/xdg/niwoe-mimeapps.list");
    let path = std::path::Path::new("/etc/xdg/niwoe-mimeapps.list");
    let user = std::path::Path::new("/home/u/.config/mimeapps.list");
    let assoc = niwoe_mime::Associations::from_texts(&[(path, text)], user);
    let expected = |category| match category {
        DefaultAppCategory::WebBrowser => Some("firefox.desktop"),
        DefaultAppCategory::Email => Some("org.niwoe.Mail.desktop"),
        DefaultAppCategory::FileManager => Some("org.gnome.Nautilus.desktop"),
        DefaultAppCategory::TextEditor => Some("org.niwoe.Preview.desktop"),
        DefaultAppCategory::ImageViewer => Some("org.niwoe.Preview.desktop"),
        DefaultAppCategory::VideoPlayer | DefaultAppCategory::AudioPlayer => {
            Some("org.niwoe.Player.desktop")
        }
        DefaultAppCategory::Pdf => Some("org.niwoe.Preview.desktop"),
        DefaultAppCategory::Archive => None,
    };
    for &category in DefaultAppCategory::ALL {
        for mime in category.all_mimes() {
            let listed = assoc.listed_default(mime, |_| true);
            assert_eq!(
                listed.as_ref().map(|(id, _)| id.as_str()),
                expected(category),
                "{mime}"
            );
            if let Some((id, origin)) = listed {
                assert_eq!(origin, niwoe_mime::Origin::System);
                // The preset names a program the category prefers.
                assert!(
                    category.preferred_desktop_ids().contains(&id.as_str())
                        || id == "firefox.desktop"
                );
            }
        }
    }
    // Nothing but the page's types: a reset clears what the file sets.
    let known: Vec<&str> = snapshot::all_types().map(|(_, m)| m).collect();
    // But for 3D bodies, Word, Excel and password databases, which have none:
    // the file manager's "Open with" chooses their program.
    let own = ["model/", "application/vnd.", "application/x-keepass2"];
    for line in text
        .lines()
        .filter(|l| l.contains('=') && !l.starts_with('#'))
    {
        let mime = line.split('=').next().unwrap();
        if own.iter().any(|o| mime.starts_with(o)) {
            continue;
        }
        assert!(known.contains(&mime), "{mime} is on no page");
    }
}
