use super::*;
use crate::clean::LinkVerdict;
use crate::store::{MessageFlags, NewMessage};

fn row(warnings: u32, dmarc: Dmarc) -> MessageRow {
    MessageRow {
        id: 4,
        account: 0,
        folder_id: 1,
        message: NewMessage {
            uid: 9,
            message_id: None,
            in_reply_to: None,
            references: None,
            from_name: "Erika".into(),
            from_address: "erika@example.org".into(),
            reply_to: String::new(),
            recipients: "Max\tmax@example.org\n\tida@example.org".into(),
            subject: "Hallo".into(),
            date: 1_798_000_000,
            size: 100,
            flags: MessageFlags::default(),
            has_attachment: false,
            has_invitation: false,
            sender_warnings: warnings,
            dmarc,
        },
        snippet: String::new(),
        has_body: true,
    }
}

#[test]
fn own_mails_say_who_gets_them() {
    assert_eq!(line(row(0, Dmarc::Pass), false).who, "Erika");
    let own = line(row(0, Dmarc::None), true);
    assert_eq!(own.who, "Max, ida@example.org");
    assert!(own.unread && !own.doubtful);
    assert!(line(row(2, Dmarc::None), false).doubtful);
    assert!(line(row(0, Dmarc::Fail), false).doubtful);
}

#[test]
fn a_mail_is_text_with_the_names_of_what_hangs_on_it() {
    let raw = b"Content-Type: multipart/mixed; boundary=x\r\n\r\n\
        --x\r\nContent-Type: text/html\r\n\r\n<p>Eins</p><script>boese()</script>\
        <br><br><br><br><p>Zwei</p>\r\n\
        --x\r\nContent-Type: application/pdf\r\n\
        Content-Disposition: attachment; filename=\"a\xE2\x80\xAEfdp.exe\"\r\n\r\n1234\r\n--x--\r\n";
    let r = reading(&row(1, Dmarc::Fail), raw, None);
    assert!(
        r.text.starts_with("Eins") && r.text.ends_with("Zwei"),
        "{}",
        r.text
    );
    assert!(!r.text.contains("boese") && !r.text.contains("\n\n\n"));
    assert_eq!(r.warnings, [SenderWarning::NameShowsOtherAddress]);
    assert!(r.forged && !r.cut);
    assert_eq!(r.attachments.len(), 1);
    // Nothing that turns the writing around.
    assert_eq!(r.attachments[0].name, "afdp.exe");

    let long = format!("Content-Type: text/plain\r\n\r\n{}", "wort ".repeat(60_000));
    let r = reading(&row(0, Dmarc::None), long.as_bytes(), None);
    assert!(r.cut && r.text.len() <= MOST_TEXT);
}

#[test]
fn a_mail_with_a_design_keeps_it_and_its_pictures() {
    for (data, text) in [("", ""), ("a", "YQ=="), ("ab", "YWI="), ("abc", "YWJj")] {
        assert_eq!(base64(data.as_bytes()), text);
    }
    let raw = "From: a@example.org\r\nContent-Type: multipart/related; boundary=x\r\n\r\n\
        --x\r\nContent-Type: text/html\r\n\r\n<b>Hallo</b><img src=cid:l@x>\r\n\
        --x\r\nContent-Type: image/png\r\nContent-ID: <l@x>\r\n\
        Content-Transfer-Encoding: base64\r\n\r\nYWJj\r\n\
        --x\r\nContent-Type: image/png\r\nContent-ID: <m@x>\r\n\
        Content-Disposition: attachment; filename=\"b.png\"\r\n\r\nzz\r\n--x--\r\n";
    let body = mime::parse_body(raw.as_bytes());
    let (web, shown) = design(raw.as_bytes(), &body, None);
    let web = web.unwrap();
    assert!(web
        .body
        .contains("<b>Hallo</b><img src=\"data:image/png;base64,YWJj\">"));
    // What shows in the mail is no attachment, what does not is one.
    assert_eq!(shown.len(), 1);
    let plain = b"From: a@example.org\r\n\r\nHallo";
    assert_eq!(design(plain, &mime::parse_body(plain), None).0, None);
}

#[test]
fn pictures_from_the_network_show_once_they_are_there() {
    let raw = b"MIME-Version: 1.0\r\nContent-Type: text/html\r\n\r\n\
        <img src=https://a.example/1.png><img src=https://a.example/2.png>";
    let before = reading(&row(0, Dmarc::None), raw, None);
    assert!(!before.loaded);
    let wanted = before.web.unwrap().remote;
    assert_eq!(wanted.len(), 2);
    let came = Loaded::from([(wanted[0].clone(), ("image/png", b"ABC".to_vec()))]);
    let after = reading(&row(0, Dmarc::None), raw, Some(&came));
    let web = after.web.unwrap();
    assert!(after.loaded && web.body.contains("data:image/png;base64,QUJD"));
    assert!(!web.body.contains("a.example"));
    assert_eq!(web.remote, [wanted[1].clone()]);
}

#[test]
fn a_search_leaves_spam_and_trash_out_unless_it_begins_there() {
    use crate::net::Folder;
    let (_dir, mut store) = crate::store::tests::store();
    let folder = |path: &str, role| Folder {
        path: path.into(),
        name: path.into(),
        role,
    };
    for account in [1, 2] {
        let all = [
            folder("INBOX", Some(Role::Inbox)),
            folder("Belege", None),
            folder("Spam", Some(Role::Spam)),
            folder("Alle", Some(Role::All)),
        ];
        store.set_folders(account, &all).unwrap();
    }
    let names = |scope| {
        let all = looked_through(&store, scope).unwrap();
        let names = all.into_iter().map(|f| f.name);
        names.collect::<Vec<_>>()
    };
    let everywhere = ["INBOX", "Belege", "INBOX", "Belege"];
    assert_eq!(names(ListScope::Unified), everywhere);
    let there = store.folders(1).unwrap();
    assert_eq!(names(ListScope::Folder(there[1].id)), everywhere);
    assert_eq!(names(ListScope::Folder(there[2].id)), ["Spam"]);
}

#[test]
fn links_are_known_in_the_text_of_every_mail() {
    let shown = |raw: &str| {
        let mail = reading(&row(0, Dmarc::None), raw.as_bytes(), None);
        let own = |(r, l): &(Range<usize>, Link)| {
            let plain = l.verdict == LinkVerdict::Plain;
            (mail.text[r.clone()].to_owned(), l.href.clone(), plain)
        };
        (
            mail.text.clone(),
            mail.links.iter().map(own).collect::<Vec<_>>(),
        )
    };
    let one = |words: &str, href: &str, plain| (words.to_owned(), href.to_owned(), plain);
    let (_, links) = shown("Subject: x\r\n\r\n\r\n\tSiehe www.a.example.\r\n");
    assert_eq!(
        links,
        [one("www.a.example", "https://www.a.example/", true)]
    );

    // Without a drawing the words of a link are all there is of it.
    let (text, links) = shown(
        "Content-Type: multipart/mixed; boundary=b\r\n\r\n\
         --b\r\nContent-Type: text/plain\r\n\r\nVorweg\r\n\
         --b\r\nContent-Type: text/html\r\n\r\n\
         <p>Bitte <a href='https://a.example/ja?x=1'> hier\r\n <b>klicken</b> </a>!\
         <p><a href='https://evil.example'>https://bank.example</a> <a href='javascript:x'>nein</a>\
         <a href='https://a.example/leer'>&#8203;</a> &#xE000;https://frei.example&#xE001;\r\n--b--",
    );
    assert_eq!(
        text,
        "Vorweg\n\nBitte hier klicken !\n\nhttps://bank.example nein https://frei.example"
    );
    assert_eq!(
        links,
        [
            one("hier", "https://a.example/ja?x=1", true),
            one("klicken", "https://a.example/ja?x=1", true),
            one("https://bank.example", "https://evil.example/", false),
            one("https://frei.example", "https://frei.example/", true),
        ]
    );
}
