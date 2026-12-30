//! Links and hosts.
use super::*;

#[test]
fn schemes() {
    assert!(check_url("https://example.com/a?b#c").is_ok());
    assert!(check_url("  HTTP://EXAMPLE.com ").is_ok());
    assert!(check_url("mailto:a@example.com?subject=x").is_ok());
    for bad in [
        "javascript:alert(1)",
        " JaVaScRiPt:alert(1)",
        "java\tscript:alert(1)",
        "data:text/html,x",
        "vbscript:x",
        "ms-msdt:x",
        "search-ms:query=x",
        "tel:123",
    ] {
        assert_eq!(check_url(bad), Err(UrlRefused::Scheme), "{bad}");
    }
    for local in [
        "file:///C:/x",
        "file://host/share",
        "\\\\host\\share",
        "//host/share",
        "\\/host/share",
        "C:\\Windows",
        "c:/x",
    ] {
        assert_eq!(check_url(local), Err(UrlRefused::LocalPath), "{local}");
    }
    for bad in [
        "",
        "   ",
        "relative/path",
        "/abs",
        "#frag",
        "http://",
        "java\0script:x",
    ] {
        assert_eq!(check_url(bad), Err(UrlRefused::Malformed), "{bad:?}");
    }
}

#[test]
fn warnings() {
    let w = |u: &str| check_url(u).unwrap().warnings;
    assert_eq!(w("https://example.com/"), vec![]);
    assert_eq!(w("http://192.168.0.1/"), vec![LinkWarning::IpAddressHost]);
    assert_eq!(w("http://0x7f.1/"), vec![LinkWarning::IpAddressHost]);
    assert_eq!(w("http://[::1]/"), vec![LinkWarning::IpAddressHost]);
    assert_eq!(
        w("https://bank.example@evil.example/"),
        vec![LinkWarning::EmbeddedCredentials]
    );
    assert_eq!(
        w("https://example.com:8443/"),
        vec![LinkWarning::UnusualPort]
    );
    assert_eq!(w("https://example.com:443/"), vec![]);
    assert_eq!(w("https://аpple.com/"), vec![LinkWarning::LookalikeDomain]);
    assert_eq!(w("mailto:x@аpple.com"), vec![LinkWarning::LookalikeDomain]);
}

#[test]
fn display_hosts() {
    assert_eq!(display_host("Example.COM"), "example.com");
    assert_eq!(display_host("xn--mller-kva.de"), "müller.de");
    assert_eq!(display_host("MÜLLER.de"), "müller.de");
    assert_eq!(display_host("日本語.jp"), "日本語.jp");
    assert_eq!(display_host("ひらがな漢字.jp"), "ひらがな漢字.jp");
    assert_eq!(display_host("пример.рф"), "пример.рф");
    assert_eq!(display_host("παράδειγμα.gr"), "παράδειγμα.gr");
    // Mixed Latin and Cyrillic.
    assert_eq!(display_host("аpple.com"), "xn--pple-43d.com");
    // Whole-script Cyrillic copy of "apple" under .com.
    assert_eq!(display_host("аррӏе.com"), "xn--80ak6aa92e.com");
    assert_eq!(display_host("xn--80ak6aa92e.com"), "xn--80ak6aa92e.com");
    // Dotless i, dot below.
    assert!(display_host("paypaı.com").starts_with("xn--"));
    assert!(display_host("ạpple.com").starts_with("xn--"));
    // Invalid punycode stays as it is.
    assert_eq!(display_host("xn--zz.com"), "xn--zz.com");
    assert_eq!(display_host("10.0.0.1"), "10.0.0.1");
    assert_eq!(display_host("a b"), "a\\u{20}b");
}

#[test]
fn registrable_domains() {
    assert_eq!(registrable("login.bank.example.co.uk"), "example.co.uk");
    assert_eq!(registrable("www.example.com"), "example.com");
    assert_eq!(registrable("evil.github.io"), "evil.github.io");
    assert_eq!(registrable("localhost"), "localhost");
    assert_eq!(registrable("10.0.0.1"), "10.0.0.1");
}

#[test]
fn text_domains() {
    assert_eq!(domains_in_text("Click here"), Vec::<String>::new());
    assert_eq!(domains_in_text("www.bank.de/login"), vec!["www.bank.de"]);
    assert_eq!(domains_in_text("https://Bank.DE."), vec!["bank.de"]);
    assert_eq!(
        domains_in_text("Mail an service@paypal.com!"),
        vec!["paypal.com"]
    );
    assert_eq!(
        domains_in_text("Version 1.5, z.B. rechnung.pdf"),
        Vec::<String>::new()
    );
    assert_eq!(domains_in_text("10.0.0.1"), vec!["10.0.0.1"]);
}

#[test]
fn plain_text_links() {
    let text =
        "Siehe (https://example.com/a_(b)) und https://x.example/p. Ende http://192.168.1.1:81/x, \
                nicht xhttp://no.example, nicht ftp://x.example";
    let links = links_in_text(text);
    let found: Vec<&str> = links.iter().map(|(r, _)| &text[r.clone()]).collect();
    assert_eq!(
        found,
        vec![
            "https://example.com/a_(b)",
            "https://x.example/p",
            "http://192.168.1.1:81/x"
        ]
    );
    assert_eq!(
        links[2].1.verdict,
        LinkVerdict::Suspicious(vec![LinkWarning::IpAddressHost, LinkWarning::UnusualPort])
    );
    let www = links_in_text("Auf WWW.verein.example/x, nicht awww.a.example oder www. und hwww");
    assert_eq!(www.len(), 1);
    assert_eq!(www[0].1.href, "https://www.verein.example/x");
    assert!(links_in_text("http:// https://").is_empty());
    assert!(links_in_text("ünïcödé https://ä.example/ö").len() == 1);
}
