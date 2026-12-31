//! From a mail as it came to the answer as it goes out.

use super::*;
use crate::store::tests::{account, message, store};

const RAW: &[u8] = b"From: Anna <anna@example.org>\r\nTo: Erika <erika@example.org>, Max <max@example.org>\r\n\
Cc: eva@example.org\r\nSubject: Samstag\r\nMessage-ID: <3@example.org>\r\n\
References: <1@example.org> <2@example.org>\r\nMIME-Version: 1.0\r\n\
Content-Type: multipart/mixed; boundary=b\r\n\r\n--b\r\nContent-Type: text/plain\r\n\r\nPasst es?\r\n\
--b\r\nContent-Type: application/pdf\r\nContent-Disposition: attachment; filename=\"../weg.pdf\"\r\n\
Content-Transfer-Encoding: base64\r\n\r\nQUJD\r\n--b--\r\n";

/// The answer to [`RAW`] as it lies ready to go, and its envelope.
fn sent(how: Answer) -> (String, Vec<String>) {
    let (_dir, mut store) = store();
    let (id, inbox, _) = account(&mut store, 1);
    let info = mime::header_info(RAW);
    let mut mail = message(7, 1_798_000_000);
    (mail.message_id, mail.references) = (info.message_id, info.references);
    store.save_messages(id, inbox, &[mail]).unwrap();
    let row = store.message_id_by_uid(inbox, 7).unwrap().unwrap();
    let row = store.message(row).unwrap().unwrap();
    let store = Arc::new(Mutex::new(store));
    let own = ["erika@example.org".to_owned()];
    let mut letter = begin(&store, &row, RAW, how, 5, &own).unwrap();
    if how == Answer::Forward {
        assert_eq!(letter.files[0].name, "weg.pdf");
        letter.to = "ida@example.org".into();
    }
    hand_over(&store, &letter, &sender("erika@example.org", "Erika")).unwrap();
    let next = lock(&store).next_letter(1).unwrap().unwrap();
    (String::from_utf8(next.mail.raw).unwrap(), next.mail.to)
}

#[test]
fn an_answer_belongs_to_the_mail_it_answers() {
    let (raw, to) = sent(Answer::ReplyAll);
    assert_eq!(
        to,
        ["anna@example.org", "max@example.org", "eva@example.org"]
    );
    assert!(raw.contains("In-Reply-To: <3@example.org>\r\n"), "{raw}");
    let info = mime::header_info(raw.as_bytes());
    let all = info.references.unwrap();
    for id in ["1@example.org", "2@example.org", "3@example.org"] {
        assert!(all.contains(id), "{all}");
    }
    assert!(raw.contains("> Passt es?") && !raw.contains("QUJD"));
}

#[test]
fn a_forwarded_mail_takes_its_files_along() {
    let (raw, to) = sent(Answer::Forward);
    assert_eq!(to, ["ida@example.org"]);
    let file = &mime::parse_body(raw.as_bytes()).attachments[0];
    assert_eq!(file.name.as_deref(), Some("weg.pdf"));
    let data = mime::part_content(raw.as_bytes(), file.index);
    assert_eq!(data.as_deref(), Some(&b"ABC"[..]));
    assert!(!raw.contains("In-Reply-To"));
}
