use super::*;

#[test]
fn the_shipped_catalogue_reads_without_error() {
    let entries = parse(KATALOG).expect("katalog.tsv");
    assert!(entries.len() >= 100, "{}", entries.len());
    assert_eq!(builtin().len(), entries.len());
    // The start page of the draft: four recommended, ten or more popular.
    let recommended: Vec<_> = entries
        .iter()
        .filter(|e| e.recommended)
        .map(|e| e.name.as_str())
        .collect();
    assert_eq!(recommended, ["Firefox", "LibreOffice", "GIMP", "VLC"]);
    assert!(entries.iter().filter(|e| e.popular).count() >= 10);
    // Every category of the sidebar has programs.
    for category in Category::ALL {
        assert!(
            entries.iter().filter(|e| e.category == category).count() >= 5,
            "{category:?}"
        );
    }
}

#[test]
fn broken_lines_are_refused_with_their_number() {
    let err = |text: &str| parse(text).unwrap_err();
    assert_eq!(err("# x\nfoo\tinternet\tFoo").line, 2);
    assert_eq!(err("foo\tirgendwo\tFoo\tBar").reason, "unknown category");
    assert_eq!(err("foo\tinternet\tFoo\tBar\ttoll").reason, "unknown mark");
    assert_eq!(err("-y\tinternet\tFoo\tBar").reason, "not a package name");
    assert_eq!(
        err("foo\tinternet\tFoo\tBar\nfoo\tspiele\tFoo\tBar").reason,
        "package listed twice"
    );
    assert_eq!(err("foo\tinternet\t\tBar").reason, "empty field");
    let ok = parse("foo\tspiele\tFoo\tBar\tbeliebt, empfohlen\n\n").unwrap();
    assert!(ok[0].popular && ok[0].recommended);
    assert_eq!(ok[0].category, Category::Games);
}

#[test]
fn desktop_categories_map_to_the_sidebar() {
    let c = |list: &[&str]| {
        Category::from_desktop(&list.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    };
    assert_eq!(c(&["GTK", "Game", "LogicGame"]), Category::Games);
    assert_eq!(c(&["Network", "WebBrowser"]), Category::Internet);
    assert_eq!(c(&["AudioVideo", "Player"]), Category::Multimedia);
    assert_eq!(c(&["Graphics", "Viewer"]), Category::Graphics);
    assert_eq!(c(&["Utility", "TextEditor"]), Category::Accessories);
    assert_eq!(c(&["Settings", "HardwareSettings"]), Category::System);
    assert_eq!(c(&[]), Category::Accessories);
    for category in Category::ALL {
        assert_eq!(Category::from_key(category.key()), Some(category));
    }
}

#[test]
fn sources_are_named() {
    for own in ["core", "extra", "multilib", "extra-testing"] {
        assert_eq!(source_label(own), "Arch-Paketquellen");
    }
    assert_eq!(source_label("niwoe"), "NIWOE-Paketquelle");
    for other in ["chaotic-aur", "niwoe-fremd", "extra2", ""] {
        assert_eq!(source_label(other), "Weitere Paketquelle");
    }
}

#[test]
fn every_type_names_programs_of_the_catalogue() {
    let types = parse_types(TYPEN, builtin()).expect("typen.tsv");
    assert!(types.len() > 30);
    assert!(parse_types("image/png\tgibtsnicht\n", builtin()).is_err());
    assert!(parse_types("kein-typ\tgimp\n", builtin()).is_err());
}

#[test]
fn a_type_finds_its_programs_then_those_of_its_family() {
    let names = |m: &str, a: &[&str]| -> Vec<String> {
        for_type(m, a).iter().map(|e| e.package.clone()).collect()
    };
    assert_eq!(names("image/x-xcf", &[])[0], "gimp");
    assert!(names("image/x-xcf", &[]).contains(&"loupe".to_string()));
    assert_eq!(names("application/zip", &[]), ["file-roller", "xarchiver"]);
    // A shell script is text: the text editors.
    assert_eq!(
        names("application/x-shellscript", &["text/plain"])[0],
        "gnome-text-editor"
    );
    assert!(names("application/x-gibtsnicht", &[]).is_empty());
}

#[test]
fn programs_are_found_by_their_types() {
    assert!(type_words("xarchiver").contains(&"zip".to_string()));
    assert!(type_words("gimp").contains(&"xcf".to_string()));
    assert!(type_words("papers").contains(&"pdf".to_string()));
    assert!(type_words("firefox").is_empty());
}

#[test]
fn every_program_has_its_english_line_and_no_line_is_left_over() {
    let packages = |text: &str| -> Vec<String> {
        text.lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .map(|line| line.split('\t').next().unwrap().to_string())
            .collect()
    };
    assert_eq!(packages(super::KATALOG_EN), packages(super::KATALOG));
    for line in super::KATALOG_EN.lines().filter(|l| !l.starts_with('#')) {
        let fields: Vec<_> = line.split('\t').collect();
        assert!(
            fields.len() == 3 && fields.iter().all(|f| !f.trim().is_empty()),
            "{line}"
        );
    }
    let mines = |language| {
        niwoe_i18n::with_language(language, || {
            let all = builtin();
            all.iter().find(|e| e.package == "gnome-mines").unwrap()
        })
    };
    assert_eq!(mines(niwoe_i18n::Language::German).name, "Minen");
    assert_eq!(mines(niwoe_i18n::Language::English).name, "Mines");
}
