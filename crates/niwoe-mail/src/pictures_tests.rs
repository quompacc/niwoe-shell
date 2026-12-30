use super::*;

#[test]
fn nothing_at_home_can_be_reached() {
    for ip in [
        "0.0.0.0",
        "10.1.2.3",
        "100.64.0.1",
        "127.0.0.1",
        "169.254.169.254",
        "172.16.0.1",
        "172.31.255.255",
        "192.168.178.1",
        "198.19.255.255",
        "224.0.0.1",
        "255.255.255.255",
        "::",
        "::1",
        "::8.8.8.8",
        "::ffff:192.168.1.1",
        "64:ff9b::192.168.1.1",
        "64:ff9b:1::1",
        "fd12::1",
        "fe80::1",
        "ff02::1",
        "2001::1",
        "2001:db8::1",
        "2002:808:808::1",
        "3fff::1",
        "4000::1",
    ] {
        assert!(!is_public(ip.parse().unwrap()), "{ip}");
    }
    for ip in [
        "1.1.1.1",
        "9.255.255.255",
        "11.0.0.0",
        "100.128.0.0",
        "172.32.0.0",
        "192.169.0.0",
        "223.255.255.255",
        "::ffff:8.8.8.8",
        "64:ff9b::8.8.8.8",
        "2001:4860:4860::8888",
        "2606:4700::1111",
        "2a00:1450:4001::1",
        "3fff:1000::1",
    ] {
        assert!(is_public(ip.parse().unwrap()), "{ip}");
    }
    // One of several addresses may be a trap.
    let all = ["192.168.1.1", "1.1.1.1", "1.1.1.1"].map(|ip| ip.parse().unwrap());
    assert_eq!(public(all.into_iter()), [all[1]]);
}

#[test]
fn only_a_plain_address_with_a_name_is_asked() {
    let host_of = |url: &str| host(&Url::parse(url).unwrap()).map(str::to_owned);
    assert_eq!(
        host_of("https://Bild.Example/a?b=c").unwrap(),
        "bild.example"
    );
    assert_eq!(host_of("https://a.example:443/x").unwrap(), "a.example");
    for url in [
        "http://a.example/",
        "https://a.example:8443/",
        "https://u:p@a.example/",
        "https://u@a.example/",
        "https://192.168.1.1/",
        "https://0x7f.1/",
        "https://[::1]/",
        "https://router/",
        "ftp://a.example/",
        "file:///etc/passwd",
        "data:image/png,x",
    ] {
        assert_eq!(host_of(url), None, "{url}");
    }
}

#[test]
fn an_address_cannot_become_a_setting_of_curl() {
    let url = "https://a.example/x\"\nurl = \"file:///etc/passwd?\\\"#teil";
    let url = Url::parse(url).unwrap();
    let there = ["1.2.3.4", "2606::1"].map(|ip| ip.parse().unwrap());
    let said = settings(&url, "a.example", &there);
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(lines.len(), 2, "{said}");
    assert!(!lines[0].contains("teil"));
    // Quoted from end to end.
    let value = lines[0].strip_prefix("url = \"").unwrap();
    let value = value.strip_suffix('"').unwrap();
    assert!(!value.replace("\\\\", "").replace("\\\"", "").contains('"'));
    assert_eq!(lines[1], "resolve = \"a.example:443:1.2.3.4,[2606::1]\"");
}

#[test]
fn answers_and_pictures_are_told_by_what_they_are() {
    let to = |said| match answer(said, Vec::new()) {
        Some(Answer::Elsewhere(url)) => Some(url.to_string()),
        _ => None,
    };
    assert_eq!(
        to("302 https://b.example/x").unwrap(),
        "https://b.example/x"
    );
    assert_eq!(to("302 "), None);
    assert!(answer("404 ", vec![1]).is_none() && answer("", vec![1]).is_none());
    assert!(matches!(answer("200 ", vec![1]), Some(Answer::Here(_))));
    assert_eq!(kind(b"\x89PNG\r\n\x1a\nrest"), Some("image/png"));
    assert_eq!(kind(b"\xff\xd8\xff\xe0"), Some("image/jpeg"));
    assert_eq!(kind(b"GIF89a"), Some("image/gif"));
    assert_eq!(kind(b"RIFF\x24\0\0\0WEBPVP8 "), Some("image/webp"));
    for other in [
        &b""[..],
        b"<svg/>",
        b"<html>",
        b"RIFF\x24\0\0\0WAVE",
        b"%PDF-1.7",
        b"GIF88a",
    ] {
        assert_eq!(kind(other), None);
    }
}

#[test]
fn what_leads_home_is_not_fetched() {
    let all = [
        "https://localhost/x.png",
        "https://127.0.0.1/x.png",
        "https://[::1]/x",
        "x",
    ];
    assert!(load(&all.map(str::to_owned)).is_empty());
    assert!(load(&[]).is_empty());
}
