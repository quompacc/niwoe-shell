use super::*;

fn cleaned(html: &str) -> Html {
    let mut out = Html::default();
    let picture = |from: Source| {
        (from == Source::Enclosed("logo@x")).then(|| "data:image/png;base64,AAAA".to_owned())
    };
    assert!(out.add(html, &picture));
    out
}

fn body(html: &str) -> String {
    let body = cleaned(html).body;
    let body = body.strip_prefix("<div>").unwrap();
    body.strip_suffix("</div>").unwrap().to_owned()
}

#[test]
fn what_is_harmless_stays() {
    let html = "<p style=\"color: red\">Hallo <b>Welt</b></p>";
    assert_eq!(body(html), html);
    // An unknown element leaves its content.
    assert_eq!(body("<o:p>a<form action=x>b</form></o:p>"), "ab");
    let page = "<html><head><title>T</title><style>.a { margin: 0 }</style></head><body>x";
    assert_eq!(body(page), "<style>.a {margin: 0}\n</style>x");
}

#[test]
fn nothing_active_or_from_elsewhere_stays() {
    for html in [
        "<script>x</script>",
        "<iframe src=https://a.example></iframe>",
        "<svg><script>x</script><a href=x>y</a></svg>",
        "<object data=x></object><embed src=x>",
        "<meta http-equiv=refresh content='0;url=https://a.example'>",
        "<base href=https://a.example/><link rel=stylesheet href=x>",
        "<img src=https://a.example/1.png><img src=file:///etc/passwd>",
        "<img src=data:image/svg+xml,x><img src=cid:other>",
        "<math><mtext><style><img src=x onerror=y></style></mtext></math>",
        "<noscript><p title='</noscript><img src=x onerror=y>'></noscript>",
    ] {
        let out = body(html);
        for bad in ["<script", "<img", "http", "src", "href", "<p", "x>"] {
            assert!(!out.contains(bad), "{html} -> {out}");
        }
    }
    let out = body(
        "<p onclick=x() style=\"background:url(https://a.example/x);margin:0\" title=t>a</p>\
         <style>@import 'x'; p { background: url(x); margin: 0 }</style>",
    );
    assert_eq!(
        out,
        "<p style=\"margin:0\">a</p><style>p {margin: 0}\n</style>"
    );
}

#[test]
fn a_link_becomes_a_number() {
    let out = cleaned(
        "<a href=\"https://a.example/x\" target=_top>a</a><a href=\"javascript:x\">b</a>\
         <a href=https://evil.example>www.bank.example.com</a>",
    );
    assert_eq!(
        out.body,
        "<div><a href=\"n:0\">a</a><a>b</a><a href=\"n:1\">www.bank.example.com</a></div>"
    );
    assert_eq!(out.links[0].href, "https://a.example/x");
    assert_eq!(out.links[0].verdict, link::LinkVerdict::Plain);
    assert_ne!(out.links[1].verdict, link::LinkVerdict::Plain);
}

#[test]
fn pictures_come_from_the_mail_or_are_counted() {
    let out = cleaned(
        "<img src=\"cid:logo%40x\" width=600px height=0 onerror=x>\
         <img src=https://a.example/1.png><img src=http://a.example/2.png>\
         <img src=https://t.example/p.gif width=1 height=1>\
         <img src=https://t.example/q.gif style=\"display: none\">",
    );
    assert_eq!(
        out.body,
        "<div><img width=\"600\" src=\"data:image/png;base64,AAAA\"></div>"
    );
    assert_eq!(
        out.remote,
        ["https://a.example/1.png", "http://a.example/2.png"]
    );
    // One that is there now, and a name in the mail that looks like it.
    let mut out = Html::default();
    let picture = |from: Source| {
        (from == Source::Web("https://a.example/1.png")).then(|| "data:x".to_owned())
    };
    let html = "<img src=https://a.example/1.png><img src=cid:https://a.example/1.png>";
    assert!(out.add(html, &picture) && out.remote.is_empty());
    assert_eq!(out.body, "<div><img src=\"data:x\"></div>");
}

#[test]
fn colours_ask_for_a_white_sheet() {
    for html in [
        "<table bgcolor=#eee><tr><td>a</table>",
        "<font color=red>a</font>",
        "<p style='color:#333'>a</p>",
        "<style>p { background: #fff }</style>",
    ] {
        assert!(cleaned(html).colored, "{html}");
    }
    assert!(!cleaned("<div dir=ltr style='margin:0'><b>a</b></div>").colored);
}

#[test]
fn parts_stay_apart_and_text_is_no_markup() {
    let mut out = Html::default();
    assert!(out.add("<a href=\"https://a.example/", &|_| None));
    out.add_text("<b> & ");
    assert!(out.add("<table><tr><td>x</div></div>", &|_| None));
    assert!(
        out.body.contains("<pre>&lt;b> &amp; </pre>"),
        "{}",
        out.body
    );
    assert!(!out.add(&"<div>".repeat(5000), &|_| None));
}

/// What stands in the wrong place in a table is moved before it, one by
/// one; that took 15 seconds for one megabyte.
#[test]
fn made_up_mails_do_not_keep_it_busy() {
    let start = std::time::Instant::now();
    let table = format!("<table>{}</table>", "<span></span>x".repeat(60_000));
    cleaned(&table);
    let pictures: String = (0..60_000)
        .map(|n| format!("<img src=\"https://example.org/{n}\">"))
        .collect();
    assert!(cleaned(&pictures).remote.len() <= 1000);
    assert!(start.elapsed().as_secs() < 8, "{:?}", start.elapsed());
}
