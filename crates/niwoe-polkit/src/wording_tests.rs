use super::*;

fn details(packages: &str, count: &str) -> HashMap<String, String> {
    HashMap::from([
        ("packages".to_string(), packages.to_string()),
        ("count".to_string(), count.to_string()),
    ])
}

fn minen(package: &str) -> Option<String> {
    (package == "gnome-mines").then(|| "Minen".to_string())
}

#[test]
fn one_package_is_named_by_its_catalogue_name() {
    let w = describe(INSTALL, "egal", &details("gnome-mines", "1"), minen);
    assert_eq!(w.title, "Minen installieren");
    assert_eq!(
        w.paragraphs,
        [
            "Zum Installieren ist das Passwort eines Administrators nötig.",
            "Paket: gnome-mines"
        ]
    );
    let w = describe(REMOVE, "", &details("gnome-mines", "1"), minen);
    assert_eq!(w.title, "Minen entfernen");
    assert_eq!(w.paragraphs[1], "Paket: gnome-mines");
    // Without a catalogue entry, the package name.
    let w = describe(INSTALL, "", &details("figlet", "1"), minen);
    assert_eq!(w.title, "figlet installieren");
}

#[test]
fn several_packages_are_counted() {
    let w = describe(INSTALL, "", &details("sl, figlet, cowsay", "3"), minen);
    assert_eq!(w.title, "3 Programme installieren");
    assert_eq!(w.paragraphs[1], "Pakete: sl, figlet, cowsay");
    let w = describe(REMOVE, "", &details("a, b … (+85)", "87"), minen);
    assert_eq!(w.title, "87 Programme entfernen");
}

#[test]
fn updates_and_the_check_have_their_own_titles() {
    let w = describe(UPDATE, "", &details("", "0"), minen);
    assert_eq!(w.title, "Aktualisierungen installieren");
    assert_eq!(w.paragraphs.len(), 1);
    let w = describe(UPDATE, "", &details("firefox", "1"), minen);
    assert_eq!(w.paragraphs[1], "Paket: firefox");
    let w = describe(REFRESH, "", &HashMap::new(), minen);
    assert_eq!(w.title, "Nach Aktualisierungen suchen");
}

#[test]
fn odd_details_never_reach_the_title() {
    // Not a package name: the title stays general, the names are shown
    // made visible below it.
    let w = describe(INSTALL, "", &details("evil\u{202e}hs.txt", "1"), minen);
    assert_eq!(w.title, "Programme installieren");
    assert_eq!(w.paragraphs[1], "Paket: evil\\u{202e}hs.txt");
    let w = describe(INSTALL, "", &details("x", "viele"), minen);
    assert_eq!(w.title, "Programme installieren");
    let w = describe(REMOVE, "", &HashMap::new(), minen);
    assert_eq!(w.title, "Programme entfernen");
    assert_eq!(w.paragraphs.len(), 1);
}

#[test]
fn other_actions_keep_polkits_message() {
    let w = describe(
        "org.freedesktop.policykit.exec",
        "Authentication is needed to run `/usr/bin/true' as the super user",
        &HashMap::new(),
        minen,
    );
    assert_eq!(w.title, GENERAL_TITLE);
    assert_eq!(
        w.paragraphs,
        ["Authentication is needed to run `/usr/bin/true' as the super user"]
    );
    let w = describe("org.example.x", " ", &HashMap::new(), minen);
    assert_eq!(w.paragraphs, [GENERAL_MESSAGE]);
    let w = describe("org.example.x", "a\u{202e}b", &HashMap::new(), minen);
    assert_eq!(w.paragraphs, ["a\\u{202e}b"]);
}

#[test]
fn the_catalogue_knows_the_mines() {
    assert_eq!(catalog_name("gnome-mines").as_deref(), Some("Minen"));
    assert_eq!(catalog_name("kein-solches-paket"), None);
}
