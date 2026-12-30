//! Reading messages.
use super::*;

fn fixture(name: &str) -> Vec<u8> {
    let path = format!("{}/testdata/mime/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(&path).unwrap()
}

fn blocks(raw: &[u8]) -> Vec<BodyText> {
    parse_body(raw).blocks
}

#[test]
fn alternative_prefers_html() {
    let raw = fixture("alternative.eml");
    let b = blocks(&raw);
    assert_eq!(b.len(), 1);
    assert!(matches!(&b[0], BodyText::Html(h) if h.contains("<b>Hallo</b>")));
    assert_eq!(snippet(&raw), "Hallo Welt, das ist die HTML-Fassung.");
}

#[test]
fn search_text_covers_every_block_without_markup() {
    let raw = fixture("mixed-inline.eml");
    let found = texts(&raw);
    assert_eq!(found.snippet, snippet(&raw));
    for part in ["Erster Teil", "Zweiter Teil", "Dritter Teil"] {
        assert!(found.search.contains(part), "{}", found.search);
    }
    assert!(!found.search.contains(['<', '\n', '\r', '\t']));

    let html = texts(&fixture("alternative.eml")).search;
    assert!(html.contains("Hallo Welt"), "{html}");
    assert!(!html.contains("<b>"));

    // Bounded, with no control characters.
    let long = format!(
        "Content-Type: text/plain; charset=utf-8\r\n\r\n{}",
        "Wort\u{1}\u{2} ".repeat(SEARCH_CHARS)
    );
    let search = texts(long.as_bytes()).search;
    assert_eq!(search.chars().count(), SEARCH_CHARS);
    assert!(!search.contains(['\u{1}', '\u{2}']));
}

/// Measurement for the search backfill: MIME parsing and HTML to text
/// per body. `cargo test -p mail --release -- --ignored --nocapture
/// search_text_speed`.
#[test]
#[ignore = "measurement"]
fn search_text_speed() {
    let paragraph = "Die Überraschung für Jürgen steht: wir treffen uns im Café am \
                     Freitag, die Unterlagen zum Angebot liegen im Team-Ordner. ";
    let plain = format!(
        "Content-Type: text/plain; charset=utf-8\r\n\r\n{}",
        paragraph.repeat(50)
    );
    let html = format!(
        "Content-Type: text/html; charset=utf-8\r\n\r\n<html><body>{}</body></html>",
        format!("<p style=\"color:#333\"><b>Hallo</b> {paragraph}</p>").repeat(150)
    );
    for (name, raw) in [("plain 6 KB", plain), ("html 30 KB", html)] {
        let started = std::time::Instant::now();
        for _ in 0..200 {
            std::hint::black_box(texts(raw.as_bytes()));
        }
        eprintln!(
            "{name}: {} bytes, {:.2} ms per body",
            raw.len(),
            started.elapsed().as_secs_f64() * 1000.0 / 200.0
        );
    }
}

#[test]
fn mixed_inline_parts_stay_separate_blocks() {
    let b = blocks(&fixture("mixed-inline.eml"));
    assert_eq!(b.len(), 3, "{b:?}");
    assert!(matches!(&b[0], BodyText::Plain(t) if t.starts_with("Erster Teil")));
    assert!(matches!(&b[1], BodyText::Html(h) if h.contains("Zweiter Teil")));
    assert!(matches!(&b[2], BodyText::Plain(t) if t.starts_with("Dritter Teil")));
}

#[test]
fn nested_alternative_in_mixed_with_attachment() {
    let raw = fixture("nested.eml");
    let body = parse_body(&raw);
    assert_eq!(body.blocks.len(), 1);
    assert!(matches!(&body.blocks[0], BodyText::Html(_)));
    assert_eq!(body.attachments.len(), 2);
    // RFC 2231 continued and encoded file name.
    assert_eq!(
        body.attachments[0].name.as_deref(),
        Some("Prüfbericht März 2026.pdf")
    );
    assert_eq!(body.attachments[0].content_type, "application/pdf");
    assert_eq!(
        part_content(&raw, body.attachments[0].index).unwrap(),
        b"%PDF-1.4\n"
    );
    // An attached message counts as attachment.
    assert_eq!(body.attachments[1].content_type, "message/rfc822");
    let message = parser().parse(&raw).unwrap();
    assert!(message.root().parts().any(|p| p.is_message()));
}

#[test]
fn cid_images_are_found_and_svg_is_not() {
    let raw = fixture("cid-images.eml");
    let body = parse_body(&raw);
    let ids: Vec<_> = body
        .inline_images
        .iter()
        .map(|i| (i.content_id.clone().unwrap(), i.content_type.clone()))
        .collect();
    assert_eq!(
        ids,
        [("logo@example.org".to_owned(), "image/png".to_owned())]
    );
    let png = part_content(&raw, body.inline_images[0].index).unwrap();
    assert!(png.starts_with(b"\x89PNG"));
}

#[test]
fn rfc2047_headers_and_charsets() {
    let raw = fixture("charsets.eml");
    let info = header_info(&raw);
    assert_eq!(info.subject, "Grüße aus Köln – ½ Preis");
    assert_eq!(
        info.from,
        [(
            Some("Jörg Müller".to_owned()),
            "joerg@example.org".to_owned()
        )]
    );
    assert_eq!(info.date, Some(1_797_073_200));
    let b = blocks(&raw);
    // ISO-8859-1 body.
    assert!(matches!(&b[0], BodyText::Plain(t) if t.contains("Grüße")));
}

#[test]
fn several_from_and_auth_results_in_order() {
    let raw = b"From: a@example.org\r\nFrom: Bank <b@example.net>\r\n\
        Authentication-Results: mx.example.net;\r\n dmarc=pass header.from=example.org\r\n\
        Authentication-Results: evil.example; dmarc=pass\r\n\
        Reply-To: c@example.com\r\nTo: x@example.org, \"Y\" <y@example.org>\r\nCc: z@example.org\r\n\
        Message-ID: <id-1@example.org>\r\nReferences: <r1@example.org> <r2@example.org>\r\n\
        Subject: Hi\r\n\r\n";
    let info = header_info(raw);
    assert_eq!(info.from.len(), 2);
    assert_eq!(info.reply_to[0].1, "c@example.com");
    assert_eq!(info.recipients.len(), 3);
    assert_eq!(
        info.auth_results,
        [
            "mx.example.net; dmarc=pass header.from=example.org",
            "evil.example; dmarc=pass"
        ]
    );
    assert_eq!(info.message_id.as_deref(), Some("id-1@example.org"));
    assert_eq!(
        info.references.as_deref(),
        Some("r1@example.org r2@example.org")
    );
}

#[test]
fn broken_mime_does_not_panic() {
    let raw = fixture("broken.eml");
    let body = parse_body(&raw);
    assert!(!body.blocks.is_empty());
    let _ = header_info(&raw);
    let _ = snippet(&raw);
    for junk in [
        &b""[..],
        b"\r\n\r\n",
        b"Content-Type: multipart/mixed\r\n\r\n--",
        b"\xff\xfe\x00",
    ] {
        let _ = parse_body(junk);
        let _ = header_info(junk);
        let _ = snippet(junk);
        assert!(part_content(junk, 7).is_none());
    }
}

#[test]
fn nesting_and_part_limits_hold() {
    // 200 levels of multipart/mixed.
    let mut deep = String::from("Subject: tief\r\n");
    for i in 0..200 {
        deep.push_str(&format!(
            "Content-Type: multipart/mixed; boundary=\"b{i}\"\r\n\r\n--b{i}\r\n"
        ));
    }
    deep.push_str("Content-Type: text/plain\r\n\r\nInnen\r\n");
    let message = parser().parse(deep.as_bytes()).unwrap();
    let count = message.parts().count();
    // Bounded by the depth limit, far below the 200 levels written.
    assert!(count <= 2 * MAX_DEPTH, "{count}");

    // 5000 parts side by side.
    let mut wide = String::from("Content-Type: multipart/mixed; boundary=\"x\"\r\n\r\n");
    for i in 0..5000 {
        wide.push_str(&format!(
            "--x\r\nContent-Type: text/plain\r\n\r\nTeil {i}\r\n"
        ));
    }
    wide.push_str("--x--\r\n");
    let message = parser().parse(wide.as_bytes()).unwrap();
    assert!(message.parts().count() <= MAX_PARTS + 1);
    assert!(parse_body(wide.as_bytes()).blocks.len() <= MAX_PARTS);
}

#[test]
fn calendar_part_marks_invitation_in_structure() {
    use async_imap::imap_proto::{BodyContentCommon, BodyContentSinglePart, ContentEncoding};
    use async_imap::imap_proto::{ContentDisposition, ContentType};
    let leaf = |ty: &'static str,
                sub: &'static str,
                disposition: Option<&'static str>,
                id: Option<&'static str>| {
        BodyStructure::Basic {
            common: BodyContentCommon {
                ty: ContentType {
                    ty: ty.into(),
                    subtype: sub.into(),
                    params: None,
                },
                disposition: disposition.map(|d| ContentDisposition {
                    ty: d.into(),
                    params: None,
                }),
                language: None,
                location: None,
            },
            other: BodyContentSinglePart {
                id: id.map(Into::into),
                md5: None,
                description: None,
                transfer_encoding: ContentEncoding::Base64,
                octets: 10,
            },
            extension: None,
        }
    };
    let multipart = |sub: &'static str, bodies| BodyStructure::Multipart {
        common: BodyContentCommon {
            ty: ContentType {
                ty: "multipart".into(),
                subtype: sub.into(),
                params: None,
            },
            disposition: None,
            language: None,
            location: None,
        },
        bodies,
        extension: None,
    };
    let invite = multipart(
        "alternative",
        vec![
            leaf("text", "plain", None, None),
            leaf("text", "calendar", None, None),
        ],
    );
    // The usual extra `invite.ics` file does not add a paperclip.
    let invite = multipart(
        "mixed",
        vec![invite, leaf("application", "ics", Some("attachment"), None)],
    );
    assert_eq!(
        structure(&invite),
        Structure {
            has_attachment: false,
            has_invitation: true
        }
    );
    let related = multipart(
        "related",
        vec![
            leaf("text", "html", None, None),
            leaf("image", "png", None, Some("<a@b>")),
        ],
    );
    assert_eq!(structure(&related), Structure::default());
    let mixed = multipart(
        "mixed",
        vec![
            leaf("text", "plain", None, None),
            leaf("application", "pdf", None, None),
        ],
    );
    assert!(structure(&mixed).has_attachment);
    let marked = multipart(
        "mixed",
        vec![
            leaf("text", "plain", None, None),
            leaf("text", "plain", Some("attachment"), None),
        ],
    );
    assert!(structure(&marked).has_attachment);
    // A message that is only a file is shown as attachment, too.
    assert!(structure(&leaf("application", "pdf", None, None)).has_attachment);
    assert_eq!(
        structure(&leaf("text", "plain", None, None)),
        Structure::default()
    );
}
