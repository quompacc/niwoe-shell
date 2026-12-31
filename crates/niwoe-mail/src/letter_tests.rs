use super::*;
use crate::mime;

const TOKEN: &str = "0123456789abcdef0123456789abcdef";

fn me() -> Person {
    Person {
        name: "Erika Müller".into(),
        address: "erika@example.org".into(),
    }
}

fn letter(to: &str) -> Letter {
    Letter {
        to: to.into(),
        subject: "Grüße".into(),
        text: "Hallo Max,\n\nbis morgen.\n".into(),
        ..Letter::default()
    }
}

fn out(letter: &Letter, files: Vec<File>) -> Built {
    build(letter, &me(), files, TOKEN, 1_798_000_000).unwrap()
}

#[test]
fn people_are_read_as_they_are_typed() {
    let got =
        people("Max <max@example.org>, ida@example.org; \"Muster, Eva\" <eva@müller.example>")
            .unwrap();
    let got: Vec<_> = got
        .iter()
        .map(|p| (p.name.as_str(), p.address.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            ("Max", "max@example.org"),
            ("", "ida@example.org"),
            ("Muster, Eva", "eva@müller.example"),
        ]
    );
    assert_eq!(people(" , ").unwrap(), []);
    for (name, address) in [("Muster, Eva", "e@a.de"), ("Max", "m@a.de"), ("", "x@a.de")] {
        let one = people(&written(name, address)).unwrap();
        assert_eq!(
            (one[0].name.as_str(), one[0].address.as_str()),
            (name, address)
        );
    }
    for bad in [
        "max",
        "max@",
        "Max <max@example.org",
        "a@b@example.org",
        "müller@example.org",
    ] {
        assert_eq!(people(bad), Err(Flaw::Address(bad.into())), "{bad}");
    }
}

#[test]
fn a_message_has_these_heads_and_no_others() {
    let built = out(&letter("Max <max@example.org>"), Vec::new());
    let raw = String::from_utf8(built.raw).unwrap();
    let (heads, _) = raw.split_once("\r\n\r\n").unwrap();
    let heads = heads.split("\r\n").filter(|l| !l.starts_with(' '));
    let mut heads: Vec<_> = heads.map(|l| l.split(':').next().unwrap()).collect();
    heads.sort_unstable();
    assert_eq!(
        heads,
        [
            "Content-Transfer-Encoding",
            "Content-Type",
            "Date",
            "From",
            "MIME-Version",
            "Message-ID",
            "Subject",
            "To"
        ]
    );
    // Neither the time zone nor the program.
    assert!(raw.contains(" +0000\r\n") && !raw.to_lowercase().contains("niwoe"));
    assert_eq!(built.message_id, format!("<{TOKEN}@example.org>"));
    let read = mime::header_info(raw.as_bytes());
    assert_eq!(read.subject, "Grüße");
    assert_eq!(read.from[0].0.as_deref(), Some("Erika Müller"));
}

#[test]
fn a_blind_copy_is_only_on_the_envelope() {
    let mut l = letter("max@example.org, eva@müller.example");
    (l.cc, l.bcc) = (
        "MAX@example.org".into(),
        "Geheim <blind@example.net>".into(),
    );
    let built = out(&l, Vec::new());
    assert!(built.to.contains(&"blind@example.net".to_owned()));
    // Letters the server need not know, coded.
    assert!(built.to.contains(&"eva@xn--mller-kva.example".to_owned()));
    let raw = String::from_utf8(built.raw).unwrap().to_lowercase();
    assert!(!raw.contains("blind") && !raw.contains("geheim") && !raw.contains("bcc"));
}

#[test]
fn nothing_typed_becomes_a_head() {
    let mut l = letter("max@example.org");
    l.subject = "a\r\nBcc: x@evil.example\u{202e}".into();
    l.answers = vec!["a> \r\nX-Evil: 1".into(), "gut@example.org".into()];
    let mut from = me();
    from.name = "E\r\nX-Evil: 1".into();
    let raw = build(&l, &from, Vec::new(), TOKEN, 0).unwrap().raw;
    let raw = String::from_utf8(raw).unwrap();
    assert!(!raw.contains("\nBcc") && !raw.contains("\nX-Evil"), "{raw}");
    assert!(raw.contains("In-Reply-To: <gut@example.org>\r\n"));
    let bad = letter("a@example.org>\r\nRCPT TO:<x@evil.example");
    assert!(matches!(
        build(&bad, &me(), Vec::new(), TOKEN, 0),
        Err(Flaw::Address(_))
    ));
    assert_eq!(
        build(&letter(" "), &me(), Vec::new(), TOKEN, 0),
        Err(Flaw::Nobody)
    );
}

#[test]
fn files_arrive_as_they_were() {
    let file = |name: &str, data: Vec<u8>| File {
        name: name.into(),
        kind: "application/pdf".into(),
        data,
    };
    let data: Vec<u8> = (0..=255).cycle().take(5000).collect();
    let mut l = letter("max@example.org");
    l.text = "x".repeat(3000);
    let built = out(&l, vec![file("../../Rechnung für Max.pdf", data.clone())]);
    assert!(built
        .raw
        .split(|b| *b == b'\n')
        .all(|line| line.len() < 999));
    let body = mime::parse_body(&built.raw);
    assert_eq!(
        body.attachments[0].name.as_deref(),
        Some("Rechnung für Max.pdf")
    );
    assert_eq!(
        mime::part_content(&built.raw, body.attachments[0].index),
        Some(data)
    );
    let large = file("a", vec![0; MOST]);
    let why = build(&l, &me(), vec![large], TOKEN, 0);
    assert_eq!(why, Err(Flaw::TooLarge));
}

fn original() -> Original {
    let who = |n: &str, a: &str| (n.to_owned(), a.to_owned());
    Original {
        from: who("Max", "max@example.org"),
        to: vec![who("", "Erika@example.org"), who("Ida", "ida@example.org")],
        cc: vec![who("Eva", "eva@example.org"), who("", "max@example.org")],
        subject: "AW: Re: Samstag".into(),
        date: 1_798_000_000,
        text: "Passt 14 Uhr?\n\n> Wann?".into(),
        message_id: Some("3@example.org".into()),
        references: Some("1@example.org 2@example.org".into()),
        ..Original::default()
    }
}

#[test]
fn a_reply_goes_where_it_should() {
    let own = ["erika@example.org".to_owned()];
    let one = answer(&original(), Answer::Reply, &own);
    assert_eq!(
        (one.to.as_str(), one.cc.as_str()),
        ("Max <max@example.org>", "")
    );
    assert_eq!(one.subject, "Re: Samstag");
    assert!(one.text.starts_with("\n\n"));
    assert!(
        one.text.ends_with(":\n> Passt 14 Uhr?\n>\n>> Wann?\n"),
        "{}",
        one.text
    );
    assert_eq!(
        one.answers,
        ["1@example.org", "2@example.org", "3@example.org"]
    );
    let all = answer(&original(), Answer::ReplyAll, &own);
    assert_eq!(all.to, "Max <max@example.org>, Ida <ida@example.org>");
    assert_eq!(all.cc, "Eva <eva@example.org>");

    let mut list = original();
    list.reply_to = vec![(String::new(), "liste@example.org".into())];
    assert_eq!(answer(&list, Answer::Reply, &own).to, "liste@example.org");
    // To what one wrote oneself: to the same people.
    let own = ["max@example.org".to_owned()];
    let more = answer(&original(), Answer::Reply, &own);
    assert_eq!(more.to, "Erika@example.org, Ida <ida@example.org>");
}

#[test]
fn a_forwarded_mail_says_what_it_was() {
    let l = answer(&original(), Answer::Forward, &[]);
    assert_eq!((l.subject.as_str(), l.to.as_str()), ("Fwd: Samstag", ""));
    assert!(l.answers.is_empty());
    assert!(l.text.contains("Max <max@example.org>") && l.text.contains("\n\nPasst 14 Uhr?"));
}

#[test]
fn a_long_talk_keeps_its_first_and_newest_mails() {
    let mut o = original();
    let ids: Vec<String> = (0..50).map(|i| format!("{i}@a.example")).collect();
    o.references = Some(ids.join(" "));
    let l = answer(&o, Answer::Reply, &[]);
    assert_eq!(l.answers.len(), MOST_IDS);
    assert_eq!(
        (l.answers[0].as_str(), l.answers[19].as_str()),
        ("0@a.example", "3@example.org")
    );
}

#[test]
fn a_link_fills_in_the_fields_and_nothing_else() {
    let link = "mailto:max@example.org,x?subject=Hallo%0D%0ABcc:%20a@b.de&body=Eins%0AZwei+3\
                &cc=eva@example.org&bcc=x@evil.example&attach=/etc/passwd&from=a@b.de";
    let l = from_link(link).unwrap();
    // With one that is none, none of that part counts.
    assert_eq!(
        (l.to.as_str(), l.cc.as_str(), l.bcc.as_str()),
        ("", "eva@example.org", "")
    );
    assert_eq!(l.subject, "Hallo Bcc: a@b.de");
    assert_eq!(l.text, "Eins\nZwei+3");
    assert!(l.files.is_empty());
    assert_eq!(
        from_link("mailto:Max@example.org").unwrap().to,
        "Max@example.org"
    );
    assert!(from_link("https://example.org").is_none());
}

#[test]
fn a_long_name_keeps_its_ending() {
    let name = file_name(&format!("{}.pdf", "ü".repeat(190)));
    assert!(name.len() <= 200 && name.ends_with("ü.pdf"), "{name}");
    assert_eq!(file_name("a.pdf"), "a.pdf");
    assert_eq!(file_name(&"x".repeat(200)).len(), 200);
}
