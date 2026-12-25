use super::*;

fn inks(name: &str, state: u8, line: &str) -> (Vec<(String, Ink)>, u8) {
    let lang = Lang::of(name, "").unwrap();
    let mut out = Inks::new();
    let state = lang.line(state, line, &mut out);
    let mut from = 0;
    let parts = out.iter().map(|(end, ink)| {
        let part = line[from..*end].to_owned();
        from = *end;
        (part, *ink)
    });
    let parts = parts.collect();
    assert_eq!(from, line.len(), "{line}");
    (parts, state)
}

fn has(name: &str, line: &str, part: &str, ink: Ink) {
    let (all, _) = inks(name, NONE, line);
    assert!(
        all.iter().any(|(t, i)| t.trim() == part && *i == ink),
        "{part} in {all:?}"
    );
}

#[test]
fn settings_have_sections_keys_and_values() {
    has("a.toml", "[druck]", "[druck]", Ink::Accent);
    has("a.toml", "wände = 6 # Rippe", "wände", Ink::Plain);
    has("a.toml", "wände = 6 # Rippe", "=", Ink::Dim);
    has("a.toml", "wände = 6 # Rippe", "6", Ink::Value);
    has("a.toml", "wände = 6 # Rippe", "# Rippe", Ink::Dim);
    has("a.toml", "x = \"a # b\"", "\"a # b\"", Ink::Value);
    has("a.yaml", "url: http://a.b", "http://a.b", Ink::Value);
}

#[test]
fn code_has_words_strings_and_comments() {
    has("a.rs", "let x = \"a\\\"b\"; // ja", "let", Ink::Accent);
    has(
        "a.rs",
        "let x = \"a\\\"b\"; // ja",
        "\"a\\\"b\"",
        Ink::Value,
    );
    has("a.rs", "let x = \"a\\\"b\"; // ja", "// ja", Ink::Dim);
    has(
        "a.rs",
        "fn f<'a>(x: &'a str)",
        "f<'a>(x: &'a str)",
        Ink::Plain,
    );
    has("a.rs", "if c == '\"' {", "'\"'", Ink::Value);
    has("a.sh", "echo ${#x} # Länge", "# Länge", Ink::Dim);
    has("a.json", "  \"name\": \"wert\"", "\"name\":", Ink::Plain);
    has("a.json", "  \"name\": \"wert\"", "\"wert\"", Ink::Value);
    has("a.html", "<a href=\"x\">T</a>", "\"x\"", Ink::Value);
    has("a.html", "<a href=\"x\">T</a>", "T", Ink::Plain);
}

#[test]
fn comments_and_strings_run_over_lines() {
    let (_, state) = inks("a.c", NONE, "x /* auf");
    let (all, state) = inks("a.c", state, "zu */ int y");
    assert_eq!(all[0], ("zu */".into(), Ink::Dim));
    assert_eq!(state, NONE);
    let (_, state) = inks("a.py", NONE, "x = \"\"\"auf");
    let (all, state) = inks("a.py", state, "noch");
    assert_eq!(all, [("noch".into(), Ink::Value)]);
    assert_eq!(inks("a.py", state, "zu\"\"\"").1, NONE);
    let lang = Lang::of("a.c", "").unwrap();
    let mut lines: Vec<String> = ["/*", "a", "*/", "b"].map(Into::into).into();
    let mut states = States::default();
    assert_eq!(states.at(lang, &lines, 1), 1);
    assert_eq!(states.at(lang, &lines, 3), NONE);
    lines[2] = "c".into();
    states.forget(2);
    assert_eq!(states.at(lang, &lines, 3), 1);
}

#[test]
fn the_name_or_the_first_line_says_the_language() {
    assert!(Lang::of("notizen.txt", "").is_none());
    assert!(Lang::of("LIESMICH", "").is_none());
    assert_eq!(Lang::of("README.MD", ""), Some(Lang::Markdown));
    assert!(Lang::of("Makefile", "").is_some());
    let script = Lang::of("start", "#!/usr/bin/env python3");
    assert_eq!(script, Lang::of("a.py", ""));
    assert_eq!(Lang::of("x", "#!/bin/sh -e"), Lang::of("a.sh", ""));
}

#[test]
fn any_line_in_any_language_is_covered_to_its_end() {
    let lines = [
        "",
        "'",
        "\"",
        "\\",
        "\"\\",
        "`",
        "/*",
        "<",
        "<!--",
        "ä'ö\"ü",
        "- `a",
        "[",
        "=",
        ": ",
        ":",
        "\"a\":",
        "\"\":",
        "'\\",
        "日本: \"語",
        "#",
        "a#b",
        "[a",
        "\t",
        "\"ä\": \"ö\"",
        "\"a\\\"b\": 1",
    ];
    let names = [
        "a.rs", "a.c", "a.js", "a.json", "a.py", "a.sh", "a.css", "a.lua", "a.toml", "a.yml",
        "a.html", "a.md", "a.diff", "a.kdl", "a.gcode",
    ];
    for name in names {
        for line in lines {
            for state in [NONE, COMMENT] {
                inks(name, state, line);
            }
        }
    }
}
