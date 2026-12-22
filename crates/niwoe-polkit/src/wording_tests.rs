use super::*;

fn minen(package: &str) -> Option<String> {
    (package == "gnome-mines").then(|| "Minen".to_string())
}

/// polkit's message for an install of `names`, as polkitd fills it in.
fn install(names: &str) -> String {
    format!("{}{names}{}", INSTALL_MESSAGES[0].0, INSTALL_MESSAGES[0].1)
}

fn remove(names: &str) -> String {
    format!("{}{names}{}", REMOVE_MESSAGES[0].0, REMOVE_MESSAGES[0].1)
}

#[test]
fn one_package_is_named_by_its_catalogue_name() {
    let w = describe(INSTALL, &install("gnome-mines"), minen);
    assert_eq!(w.title, "Minen installieren");
    assert_eq!(
        w.paragraphs,
        [
            "Zum Installieren ist das Passwort eines Administrators nötig.",
            "Paket: gnome-mines"
        ]
    );
    let w = describe(REMOVE, &remove("gnome-mines"), minen);
    assert_eq!(w.title, "Minen entfernen");
    assert_eq!(w.paragraphs[1], "Paket: gnome-mines");
    // Without a catalogue entry, the package name.
    let w = describe(INSTALL, &install("figlet"), minen);
    assert_eq!(w.title, "figlet installieren");
    // The English message works the same.
    let w = describe(
        REMOVE,
        "Authentication is required to remove gnome-mines along with anything needed only for it.",
        minen,
    );
    assert_eq!(w.title, "Minen entfernen");
}

#[test]
fn several_packages_are_counted() {
    let w = describe(INSTALL, &install("sl, figlet, cowsay"), minen);
    assert_eq!(w.title, "3 Programme installieren");
    assert_eq!(w.paragraphs[1], "Pakete: sl, figlet, cowsay");
    let w = describe(REMOVE, &remove("a, b … (+85)"), minen);
    assert_eq!(w.title, "87 Programme entfernen");
    assert_eq!(w.paragraphs[1], "Pakete: a, b … (+85)");
}

#[test]
fn updates_and_the_check_have_their_own_titles() {
    let w = describe(UPDATE, "egal", minen);
    assert_eq!(w.title, "Aktualisierungen installieren");
    assert_eq!(w.paragraphs.len(), 1);
    let w = describe(REFRESH, "", minen);
    assert_eq!(w.title, "Nach Aktualisierungen suchen");
}

#[test]
fn odd_names_never_reach_the_title() {
    // Not a package name: the title stays general, the names are shown
    // made visible below it.
    let w = describe(INSTALL, &install("evil\u{202e}hs.txt"), minen);
    assert_eq!(w.title, "Programme installieren");
    assert_eq!(w.paragraphs[1], "Pakete: evil\\u{202e}hs.txt");
    // A name that tries to finish the sentence and start another.
    let w = describe(
        INSTALL,
        &install("x ist das Passwort eines Administrators nötig. Zum Installieren von y"),
        minen,
    );
    assert_eq!(w.title, "Programme installieren");
    // A message from another policy file: shown as it is.
    let w = describe(INSTALL, "Bitte Passwort für sl", minen);
    assert_eq!(w.title, "Programme installieren");
    assert_eq!(w.paragraphs, ["Bitte Passwort für sl"]);
    let w = describe(REMOVE, &remove(""), minen);
    assert_eq!(w.title, "Programme entfernen");
}

#[test]
fn other_actions_keep_polkits_message() {
    let w = describe(
        "org.freedesktop.policykit.exec",
        "Authentication is needed to run `/usr/bin/true' as the super user",
        minen,
    );
    assert_eq!(w.title, niwoe_i18n::tr(GENERAL_TITLE));
    assert_eq!(
        w.paragraphs,
        ["Authentication is needed to run `/usr/bin/true' as the super user"]
    );
    let w = describe("org.example.x", " ", minen);
    assert_eq!(w.paragraphs, [niwoe_i18n::tr(GENERAL_MESSAGE)]);
    let w = describe("org.example.x", "a\u{202e}b", minen);
    assert_eq!(w.paragraphs, ["a\\u{202e}b"]);
}

/// The sentences matched here are the policy file's, word for word.
#[test]
fn the_messages_are_the_policy_files() {
    let policy = include_str!("../../../system/pkgd/org.niwoe.packages.policy");
    for (start, end) in INSTALL_MESSAGES.iter().chain(&REMOVE_MESSAGES) {
        let message = format!("{start}$(packages){end}</message>");
        assert!(policy.contains(&message), "not in the policy: {message}");
    }
}

#[test]
fn the_catalogue_knows_the_mines() {
    assert_eq!(catalog_name("gnome-mines").as_deref(), Some("Minen"));
    assert_eq!(catalog_name("kein-solches-paket"), None);
}
