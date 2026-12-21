use super::*;

const SAMPLE: &str = "paket\thomepage\tmetadata_license\tbeschreibung\tsprache\n\
# a comment\n\
gimp\thttps://www.gimp.org/\tCC0-1.0\tGIMP bearbeitet Fotos.\\n• Ebenen und Masken\\n• Viele Formate\tde\n\
krita\thttps://krita.org\tCC0-1.0\tKrita is a painting program.\ten\n\
bad name\thttps://x.org\tCC0\ttext\tde\n\
short\thttps://x.org\tCC0\ttoo few\n\
unknown\thttps://x.org\tCC0\ttext\tfr\n\
gimp\thttps://other.org\tCC0\tzweite Zeile\tde\n\
evil\tjavascript:alert(1)\tCC0\tA\u{202e}B\u{1b}[2J\u{200b}C\\n\\n   \\nD\tde\n";

#[test]
fn reads_the_contract_and_skips_what_does_not_fit_it() {
    let details = parse_details(SAMPLE);
    let mut names: Vec<_> = details.keys().cloned().collect();
    names.sort();
    assert_eq!(names, ["evil", "gimp", "krita"]);
    let gimp = &details["gimp"];
    assert_eq!(gimp.homepage, "https://www.gimp.org/");
    assert_eq!(gimp.metadata_license, "CC0-1.0");
    assert_eq!(gimp.language, Language::German);
    assert_eq!(
        gimp.description,
        [
            Paragraph::Text("GIMP bearbeitet Fotos.".into()),
            Paragraph::Bullet("Ebenen und Masken".into()),
            Paragraph::Bullet("Viele Formate".into()),
        ]
    );
    assert_eq!(details["krita"].language, Language::English);
}

#[test]
fn strips_control_and_invisible_characters_and_unsafe_addresses() {
    let evil = &parse_details(SAMPLE)["evil"];
    assert_eq!(evil.homepage, "");
    assert_eq!(
        evil.description,
        [
            Paragraph::Text("AB[2JC".into()),
            Paragraph::Text("D".into())
        ]
    );
    assert_eq!(clean("  a \t b  ", 10), "a b");
    assert_eq!(clean("abcdef", 3), "abc");
}

#[test]
fn a_long_description_is_cut_at_the_limit() {
    let long = format!("{}\\n{}", "a".repeat(1000), "b ".repeat(400));
    let parts = paragraphs(&long);
    let total: usize = parts.iter().map(|p| p.text().chars().count()).sum();
    assert!(total <= MAX_DESCRIPTION, "{total}");
    assert!(parts.last().unwrap().text().ends_with('…'));
    let many = "x\\n".repeat(100);
    assert!(paragraphs(&many).len() <= MAX_PARAGRAPHS);
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("niwoe-catalog-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("icons")).unwrap();
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn loads_a_directory_and_prefers_svg_icons() {
    let tmp = TempDir::new("load");
    std::fs::write(tmp.0.join("details.tsv"), SAMPLE).unwrap();
    for file in ["gimp.svg", "gimp.png", "krita.png", "no name.svg", "x.txt"] {
        std::fs::write(tmp.0.join("icons").join(file), b"x").unwrap();
    }
    std::fs::create_dir(tmp.0.join("icons/dir.svg")).unwrap();
    let data = load(&tmp.0);
    assert_eq!(data.details.len(), 3);
    let mut icons: Vec<_> = data.icons.keys().cloned().collect();
    icons.sort();
    assert_eq!(icons, ["gimp", "krita"]);
    assert!(data.icons["gimp"].ends_with("gimp.svg"));
    assert!(data.icons["krita"].ends_with("krita.png"));
}

#[test]
fn a_missing_directory_is_empty_data() {
    let data = load(Path::new("/nonexistent/niwoe/catalog"));
    assert_eq!(data, Data::default());
}
