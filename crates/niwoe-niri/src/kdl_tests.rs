use super::*;

fn one(text: &str) -> Node {
    let mut nodes = parse(text).unwrap();
    assert_eq!(nodes.len(), 1, "{nodes:?}");
    nodes.remove(0)
}

fn s(text: &str) -> Value {
    Value::String(text.into())
}

#[test]
fn nodes_carry_arguments_properties_and_children() {
    let node =
        one(r#"Mod+T repeat=false hotkey-overlay-title="Terminal" { spawn "kitty" "-e" "htop"; }"#);
    assert_eq!(node.name, "Mod+T");
    assert!(node.args.is_empty());
    assert_eq!(node.prop("repeat"), Some(&Value::Bool(false)));
    assert_eq!(node.prop("hotkey-overlay-title"), Some(&s("Terminal")));
    assert_eq!(node.children.len(), 1);
    assert_eq!(node.children[0].name, "spawn");
    assert_eq!(node.children[0].args, [s("kitty"), s("-e"), s("htop")]);
}

#[test]
fn values_of_every_kind() {
    let node = one("n 3 -1.5 0x1F 1_000 true false null \"x\" title=null cooldown-ms=150");
    assert_eq!(
        node.args,
        [
            Value::Number("3".into()),
            Value::Number("-1.5".into()),
            Value::Number("0x1F".into()),
            Value::Number("1000".into()),
            Value::Bool(true),
            Value::Bool(false),
            Value::Null,
            s("x"),
        ]
    );
    assert_eq!(node.prop("title"), Some(&Value::Null));
    assert_eq!(node.prop("cooldown-ms"), Some(&Value::Number("150".into())));
}

#[test]
fn comments_of_every_kind_are_skipped() {
    let text = "// a line\n\
        a /* inline */ 1 // after\n\
        /* a /* nested */ block\n over lines */\n\
        /-b 2\n\
        c 3 /-4 5 /-key=6 key=7\n\
        d /-{ gone; } \n\
        /- e { f; }\n";
    let nodes = parse(text).unwrap();
    let names: Vec<_> = nodes.iter().map(|n| n.name.as_str()).collect();
    assert_eq!(names, ["a", "c", "d"]);
    assert_eq!(nodes[0].args, [Value::Number("1".into())]);
    assert_eq!(
        nodes[1].args,
        [Value::Number("3".into()), Value::Number("5".into())]
    );
    assert_eq!(nodes[1].prop("key"), Some(&Value::Number("7".into())));
    assert!(nodes[2].children.is_empty());
}

#[test]
fn strings_with_escapes_and_raw_strings() {
    let node = one(r##"n "a\"b\\c\/d\n\t\u{e4}" r"C:\path" r#"say "hi""# "multi
line""##);
    assert_eq!(
        node.args,
        [
            s("a\"b\\c/d\n\tä"),
            s(r"C:\path"),
            s(r#"say "hi""#),
            s("multi\nline")
        ]
    );
}

#[test]
fn semicolons_braces_and_continuations_end_nodes() {
    let nodes = parse("a; b 1; c { d; e }\nf \\\n  2 \\ // note\n  3\ng").unwrap();
    let names: Vec<_> = nodes.iter().map(|n| n.name.as_str()).collect();
    assert_eq!(names, ["a", "b", "c", "f", "g"]);
    assert_eq!(nodes[2].children.len(), 2);
    assert_eq!(
        nodes[3].args,
        [Value::Number("2".into()), Value::Number("3".into())]
    );
}

#[test]
fn type_annotations_and_quoted_names_are_read() {
    let node = one(r#"(t)"Mod+Shift+Slash" (u8)x=(s)"v" { (a)spawn "x"; }"#);
    assert_eq!(node.name, "Mod+Shift+Slash");
    assert_eq!(node.prop("x"), Some(&s("v")));
    assert_eq!(node.children[0].name, "spawn");
}

#[test]
fn windows_line_ends_and_unicode_names() {
    let nodes = parse("a 1\r\nb \"ü\"\r\nÜbersicht\r\n").unwrap();
    assert_eq!(nodes.len(), 3);
    assert_eq!(nodes[2].name, "Übersicht");
}

#[test]
fn broken_documents_are_errors_with_a_line() {
    for (text, line) in [
        ("a {\n b;\n", 3),
        ("a \"open\n", 2),
        ("a }", 1),
        ("a\n/* open", 2),
        ("a bare", 1),
        ("a 1=2", 1),
        ("a { b; } c", 1),
        ("a\"x\"", 1),
        ("a \"\\q\"", 1),
        ("a \"\\u{110000}\"", 1),
        ("a r#\"open\"", 1),
        ("a \\ b", 1),
        ("3 a", 1),
    ] {
        let error = parse(text).expect_err(text);
        assert_eq!(error.line, line, "{text:?}: {error}");
    }
}

#[test]
fn deep_nesting_is_refused_not_a_stack_overflow() {
    let deep = "a {".repeat(100_000);
    assert_eq!(
        parse(&deep).unwrap_err().message,
        "blocks nested too deeply"
    );
    let fine = format!("{}{}", "a {".repeat(MAX_DEPTH), "}".repeat(MAX_DEPTH));
    assert!(parse(&fine).is_ok());
    let comments = format!("{}{}", "/*".repeat(100_000), "*/".repeat(100_000));
    assert!(parse(&comments).unwrap().is_empty());
}

#[test]
fn garbage_never_panics() {
    let samples = [
        "\u{0}",
        "{",
        "}",
        "(",
        "(a",
        "(a)",
        "/-",
        "/",
        "/*",
        "*/",
        "\\",
        "r",
        "r#",
        "r\"",
        "a=",
        "a b=",
        "a b=(",
        "\"",
        "a \"\\u{",
        "a \"\\u{zz}\"",
        "a;;;",
        "ä ö ü",
        "a 1e",
        "-",
        "+",
        "a -",
        "a r#\"x\"#",
        "/-/-a",
        "a /-",
        "a /- {",
        "a {/-}",
    ];
    for sample in samples {
        let _ = parse(sample);
    }
    // Every cut of a real configuration.
    let text = include_str!("fixtures/niwoe-config.kdl");
    for (i, _) in text.char_indices().step_by(7) {
        let _ = parse(&text[..i]);
    }
}
