use super::*;
use std::collections::BTreeSet;
use std::path::Path;

#[test]
fn the_setting_wins_then_the_locale_in_posix_order() {
    let env = |pairs: &'static [(&str, &str)]| {
        move |name: &str| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.to_string())
        }
    };
    use Language::{English, German};
    let choose = |setting, variable: &dyn Fn(&str) -> Option<String>| {
        super::choose(setting, variable, String::new)
    };
    assert_eq!(
        choose(Some("en"), &env(&[("LANG", "de_DE.UTF-8")])),
        English
    );
    assert_eq!(choose(None, &env(&[("LANG", "de_DE.UTF-8")])), German);
    assert_eq!(choose(Some(""), &env(&[("LANG", "de_AT@euro")])), German);
    assert_eq!(
        choose(
            None,
            &env(&[
                ("LC_ALL", ""),
                ("LC_MESSAGES", "en_US.UTF-8"),
                ("LANG", "de")
            ])
        ),
        English
    );
    assert_eq!(choose(None, &env(&[("LANG", "fr_FR.UTF-8")])), English);
    assert_eq!(choose(None, &env(&[("LANG", "C")])), English);
    assert_eq!(choose(None, &env(&[])), English);
    let system = || "LC_TIME=C\nLANG=\"de_DE.UTF-8\"\n".to_string();
    assert_eq!(super::choose(None, env(&[]), system), German);
    assert_eq!(
        super::choose(None, env(&[("LANG", "en_GB.UTF-8")]), system),
        English
    );
}

#[test]
fn values_are_filled_in_once_and_never_read_as_text() {
    assert_eq!(fill("{a} of {b}", &[("a", &3), ("b", &"{a}")]), "3 of {a}");
    assert_eq!(fill("{a} {unknown} {", &[("a", &1)]), "1 {unknown} {");
}

#[test]
fn a_missing_translation_is_english_and_notes_are_never_shown() {
    for language in Language::ALL {
        with_language(language, || {
            assert_eq!(tr("Not in the table"), "Not in the table");
            assert_eq!(tr("Not there##verb"), "Not there");
        });
    }
}

#[test]
fn numbers_take_the_decimal_sign_of_the_language() {
    with_language(Language::German, || assert_eq!(decimal(59.94, 2), "59,94"));
    with_language(Language::German, || {
        assert_eq!(date(2026, 12, 3), "03.12.2026")
    });
    with_language(Language::English, || {
        assert_eq!(date(2026, 12, 3), "2026-12-03")
    });
    with_language(Language::English, || assert_eq!(decimal(125.0, 1), "125.0"));
}

fn placeholders(text: &str) -> BTreeSet<&str> {
    text.split('{')
        .skip(1)
        .filter_map(|part| part.split_once('}'))
        .map(|(name, _)| name)
        .collect()
}

#[test]
fn every_line_is_complete_unique_and_keeps_the_placeholders() {
    let mut seen = BTreeSet::new();
    for line in GERMAN.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (english, german) = line.split_once('\t').expect(line);
        assert!(!english.is_empty() && !german.is_empty(), "{line}");
        assert!(!german.contains('\t') && !german.contains("##"), "{line}");
        assert!(seen.insert(english), "twice: {english}");
        assert_eq!(placeholders(english), placeholders(german), "{line}");
    }
}

/// The literal texts of every `t!` and `mark!` in `source`.
fn texts(source: &str) -> Vec<String> {
    let mut found = Vec::new();
    for call in ["t!(", "mark!("] {
        for (at, _) in source.match_indices(call) {
            let before = source[..at].chars().next_back();
            if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                continue; // format!(, assert!( and the like
            }
            let Some(literal) = source[at + call.len()..].trim_start().strip_prefix('"') else {
                continue;
            };
            let mut text = String::new();
            let mut chars = literal.chars();
            while let Some(c) = chars.next() {
                match c {
                    '"' => break,
                    '\\' => match chars.next() {
                        Some('n') => text.push('\n'),
                        Some(other) => text.push(other),
                        None => break,
                    },
                    c => text.push(c),
                }
            }
            found.push(text);
        }
    }
    found
}

fn read_sources(dir: &Path, used: &mut BTreeSet<String>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            read_sources(&path, used);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            used.extend(texts(&std::fs::read_to_string(&path).unwrap()));
        }
    }
}

#[test]
fn every_text_has_a_german_line_and_every_line_a_text() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut used = BTreeSet::new();
    for entry in std::fs::read_dir(crates).unwrap() {
        let path = entry.unwrap().path();
        if !path.ends_with("niwoe-i18n") && path.join("src").is_dir() {
            read_sources(&path.join("src"), &mut used);
        }
    }
    // Here the rest is only examples.
    used.extend(texts(include_str!("week.rs")));
    let there: BTreeSet<String> = lines().map(|(english, _)| english.to_string()).collect();
    let missing: Vec<_> = used.difference(&there).collect();
    let unused: Vec<_> = there.difference(&used).collect();
    assert!(missing.is_empty(), "no German in de.tsv: {missing:#?}");
    assert!(unused.is_empty(), "in de.tsv, used nowhere: {unused:#?}");
}

#[test]
fn the_source_reader_finds_wrapped_and_escaped_texts_only() {
    let source = r#"t!("A"), t!(
        "B \"q\" {n}", n = 1) format!("C") mark!("D") print!("E")"#;
    assert_eq!(texts(source), ["A", "B \"q\" {n}", "D"]);
}

#[test]
fn a_text_is_the_same_however_it_is_written() {
    assert_eq!(plain("Älteste STRASSE, Zoë"), "alteste strasse, zoe");
    assert_eq!(plain("Straße"), plain("STRASSE"));
    // One letter, or a letter and its dots.
    assert_eq!(plain("Mu\u{308}ller"), plain("Müller"));
}
