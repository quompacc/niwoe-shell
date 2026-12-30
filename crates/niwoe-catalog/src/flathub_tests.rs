use super::*;

const XML: &str = r#"<?xml version="1.0"?>
<components version="0.16" origin="flathub">
<component type="runtime"><id>org.gnome.Platform</id><name>GNOME</name></component>
<component type="desktop-application">
    <id>org.gnome.Calculator</id>
    <name>Calculator</name>
    <name xml:lang="de">Taschenrechner</name>
    <summary>Do arithmetic &amp; more</summary>
    <summary xml:lang="de">Rechnen &amp; mehr</summary>
    <project_license>GPL-3.0-or-later</project_license>
    <description><p>Solves   things.</p></description>
    <description xml:lang="de"><p>Löst <em>Gleichungen</em>, schnell.</p><ul><li>Einfach</li><li>Finanzen</li></ul></description>
    <developer id="org.gnome"><name>The GNOME Project</name></developer>
    <replaces><id>gnome-calculator.desktop</id></replaces>
    <launchable type="desktop-id">org.gnome.Calculator.desktop</launchable>
    <icon type="stock">org.gnome.Calculator</icon>
    <url type="help">https://help.example/</url>
    <url type="homepage">https://apps.gnome.org/Calculator</url>
    <categories><category>Utility</category><category>GNOME</category></categories>
    <releases><release version="1"><description><p>News</p></description></release></releases>
    <custom><value key="flathub::verification::verified">true</value><value key="flathub::verification::method">x</value></custom>
    <bundle type="flatpak" runtime="org.gnome.Platform/x86_64/51" sdk="s">app/org.gnome.Calculator/x86_64/stable</bundle>
</component><component type="desktop-application"><id>com.spotify.Client</id><name>Spotify</name>
    <summary>Music</summary><categories><category>Audio</category></categories></component>
<component type="desktop-application"><id>--user</id><name>Evil</name></component>
</components>"#;

fn all(language: &str) -> Vec<App> {
    read(&mut XML.as_bytes(), language, None).unwrap()
}

#[test]
fn programs_are_read_in_the_language_and_the_rest_left_out() {
    let apps = all("de");
    let ids: Vec<_> = apps.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(ids, ["org.gnome.Calculator", "com.spotify.Client"]);
    let calc = &apps[0];
    assert_eq!(
        (calc.name.as_str(), calc.summary.as_str()),
        ("Taschenrechner", "Rechnen & mehr")
    );
    assert_eq!(calc.homepage, "https://apps.gnome.org/Calculator");
    assert_eq!(calc.developer, "The GNOME Project");
    assert_eq!(calc.runtime, "org.gnome.Platform/x86_64/51");
    assert!(calc.verified && calc.description.is_empty());
    assert_eq!(all("en")[0].summary, "Do arithmetic & more");
    // Nothing of the first leaks into the second.
    let spotify = &apps[1];
    assert!(!spotify.verified && spotify.homepage.is_empty());
    assert_eq!(spotify.name, "Spotify", "no translation: the original");
    assert_eq!(spotify.desktop_id, "com.spotify.Client.desktop");
    assert_eq!(spotify.category(), Category::Multimedia);
}

#[test]
fn one_program_comes_with_its_description() {
    let one = |lang| read(&mut XML.as_bytes(), lang, Some("org.gnome.Calculator")).unwrap();
    let german = one("de");
    assert_eq!(german.len(), 1);
    assert_eq!(
        german[0].description,
        [
            Paragraph::Text("Löst Gleichungen, schnell.".into()),
            Paragraph::Bullet("Einfach".into()),
            Paragraph::Bullet("Finanzen".into()),
        ]
    );
    assert_eq!(
        one("en")[0].description,
        [Paragraph::Text("Solves things.".into())]
    );
}

#[test]
fn a_cut_or_broken_file_is_no_panic() {
    for end in (0..XML.len())
        .step_by(7)
        .filter(|e| XML.is_char_boundary(*e))
    {
        read(&mut &XML.as_bytes()[..end], "de", None).unwrap();
    }
    read(&mut "</component></x><component".as_bytes(), "de", None).unwrap();
}

#[test]
fn only_real_ids_reach_flatpak() {
    assert!(valid_id("org.gnome.Calculator") && valid_id("io.github._0xabc.App-x"));
    for bad in [
        "", "gimp", "org.gimp", "--user", "org.x.-y", "org..x", "a.b.c/d", "a.b.c d",
    ] {
        assert!(!valid_id(bad), "{bad}");
    }
}

#[test]
fn the_names_a_package_may_have() {
    assert_eq!(
        all("en")[0].package_names(),
        ["gnome-calculator", "calculator"]
    );
}

/// The real file, when there is one: `NIWOE_APPSTREAM=…/appstream.xml`.
#[test]
fn flathubs_own_file_when_given() {
    let Some(path) = std::env::var_os("NIWOE_APPSTREAM") else {
        return;
    };
    let open = || io::BufReader::new(std::fs::File::open(&path).unwrap());
    let start = std::time::Instant::now();
    let apps = read(&mut open(), "de", None).unwrap();
    println!("{} programs in {:?}", apps.len(), start.elapsed());
    assert!(apps.len() > 3000);
    let start = std::time::Instant::now();
    let one = read(&mut open(), "de", Some("org.videolan.VLC")).unwrap();
    println!("{:#?} in {:?}", one[0], start.elapsed());
    assert!(!one[0].description.is_empty());
}

#[test]
fn a_package_is_the_same_program_by_its_web_page() {
    let urls = [
        "https://apps.gnome.org/Blanket".to_string(),
        "https://github.com/rafaelmardojai/blanket/issues".into(),
    ];
    // Written a little differently.
    assert!(same_project("https://apps.gnome.org//Blanket/", &urls));
    assert!(same_project(
        "http://github.com/rafaelmardojai/blanket",
        &urls
    ));
    assert!(!same_project(
        "https://github.com/rafaelmardojai/blank",
        &urls
    ));
    assert!(!same_project("https://example.org", &urls));
    assert!(!same_project("", &urls));
}
