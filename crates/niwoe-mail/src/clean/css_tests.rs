use super::*;

#[test]
fn harmless_css_survives() {
    assert_eq!(
        filter_declarations("color: red; font-family: 'A;B', sans-serif ;margin:0"),
        "color: red; font-family: 'A;B', sans-serif; margin:0"
    );
    let sheet = "<!-- body { color: #333 } @media (max-width: 600px) { .a { width: 100% } } -->";
    let out = filter_stylesheet(sheet);
    assert!(out.contains("color: #333"), "{out}");
    assert!(
        out.contains("@media (max-width: 600px) {.a {width: 100%}"),
        "{out}"
    );
}

#[test]
fn network_and_code_are_removed() {
    for css in [
        "background: url(http://evil.example/x)",
        "background: URL( 'http://evil.example/x' )",
        "background: u\\72l(http://evil.example/x)",
        "background: u\\000072 l(x)",
        "background: \\75\\72\\6c(x)",
        "background: u\\rl(x)",
        "background: image-set('a.png' 1x)",
        "background: -webkit-image-set('a.png' 1x)",
        "width: expression(alert(1))",
        "behavior: url(x.htc)",
        "-moz-binding: url(x.xml#y)",
        "background-image: src('x')",
        "list-style: u/**/rl(x)",
    ] {
        assert!(is_suspicious(css), "{css}");
        assert_eq!(
            filter_declarations(&format!("color:red;{css};margin:0")),
            "color:red; margin:0",
            "{css}"
        );
    }
    let sheet = "@import 'x.css'; @IMPORT url(y.css); @\\69mport 'z.css';\
                 @font-face { font-family: A; src: url(f.woff) }\
                 .a { color: red; background: url(x) } .b { color: blue }";
    let out = filter_stylesheet(sheet);
    assert_eq!(out, ".a {color: red}\n.b {color: blue}\n");
}

#[test]
fn string_and_comment_tricks_fail_closed() {
    // A comment opener inside a string must not hide what follows.
    assert!(is_suspicious(
        "content: '/*'; background: url(x); content: '*/'"
    ));
    // Unterminated block: closed, still filtered.
    assert_eq!(
        filter_stylesheet(".a { color: red; background: url(x)"),
        ".a {color: red}\n"
    );
    // Breaking out of the style element.
    assert_eq!(filter_stylesheet(".a { content: '</style><script>' }"), "");
    // Deep nesting.
    let deep = "@media all {".repeat(20) + ".a{color:red}" + &"}".repeat(20);
    assert!(!filter_stylesheet(&deep).contains("color"));
}

#[test]
fn hiding_styles() {
    for hidden in [
        "display:none",
        "DISPLAY : None !important",
        "border:0; display:none",
        "visibility:hidden",
        "visibility: collapse",
        "opacity:0",
        "opacity: .0",
        "opacity:0.01",
        "opacity:1%",
        "width:1px",
        "height: 2px",
        "width:0",
        "height:0em",
        "max-width:1px",
        "max-height:0",
        "width:1.5px;height:300px",
        "di\\73play:none",
        "display:/* x */none",
    ] {
        assert!(hides_element(hidden), "{hidden}");
    }
    for shown in [
        "",
        "display:block",
        "visibility:visible",
        "opacity:0.5",
        "opacity:50%",
        "width:3px",
        "width:2em",
        "width:100%",
        "max-width:100%",
        "min-width:1px",
        "line-height:1px",
        "border-width:1px",
        "width:-1px",
        "width:auto",
        "color:red",
    ] {
        assert!(!hides_element(shown), "{shown}");
    }
}

#[test]
fn escapes_decode() {
    assert_eq!(decode("\\75 rl"), "url");
    assert_eq!(decode("\\55RL"), "url");
    assert_eq!(decode("\\\\75"), "\\75");
    assert_eq!(decode("a\\\nb"), "ab");
    assert_eq!(decode("\\0"), "\u{FFFD}");
    assert_eq!(decode("\\110000"), "\u{FFFD}");
}
