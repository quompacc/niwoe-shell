use super::*;
use crate::net::test_server::{self, chunk, contains, line, rest, send, PASSWORD};

fn local(port: u16, security: Security) -> Server {
    Server {
        host: "127.0.0.1".into(),
        port,
        security,
        user: "user@example.com".into(),
    }
}

async fn run(server: Server) -> Trouble {
    log_in(&server, PASSWORD).await.unwrap_err()
}

/// Nothing that could carry credentials reached the server.
fn assert_no_credentials(seen: &[u8]) {
    assert!(!contains(seen, PASSWORD.as_bytes()));
    assert!(!contains(seen, b"AUTH"));
    assert!(!contains(seen, b"user@example.com"));
}

#[tokio::test]
async fn implicit_tls_to_a_plaintext_server_fails_without_auth() {
    let (port, server) = test_server::spawn(|mut conn| async move {
        send(&mut conn, "220 fake ESMTP\r\n").await;
        rest(conn, Vec::new()).await
    })
    .await;
    assert_eq!(run(local(port, Security::Tls)).await, Trouble::Unsafe);
    assert_no_credentials(&server.await.unwrap());
}

#[tokio::test]
async fn required_starttls_not_offered_fails_without_auth() {
    let (port, server) = test_server::spawn(|mut conn| async move {
        let mut seen = Vec::new();
        send(&mut conn, "220 fake ESMTP\r\n").await;
        line(&mut conn, &mut seen).await;
        send(&mut conn, "250-fake\r\n250 AUTH PLAIN LOGIN\r\n").await;
        rest(conn, seen).await
    })
    .await;
    assert_eq!(run(local(port, Security::StartTls)).await, Trouble::Unsafe);
    let seen = server.await.unwrap();
    assert!(contains(&seen, b"EHLO"));
    assert_no_credentials(&seen);
}

#[tokio::test]
async fn injected_plaintext_after_starttls_fails_without_auth() {
    let (port, server) = test_server::spawn(|mut conn| async move {
        let mut seen = Vec::new();
        send(&mut conn, "220 fake ESMTP\r\n").await;
        line(&mut conn, &mut seen).await;
        send(
            &mut conn,
            "250-fake\r\n250-STARTTLS\r\n250 AUTH PLAIN LOGIN\r\n",
        )
        .await;
        line(&mut conn, &mut seen).await;
        // "NO STARTTLS" (2021): a reply smuggled in before the handshake.
        send(&mut conn, "220 go ahead\r\n250-fake\r\n250 AUTH PLAIN\r\n").await;
        rest(conn, seen).await
    })
    .await;
    assert_eq!(run(local(port, Security::StartTls)).await, Trouble::Unsafe);
    let seen = server.await.unwrap();
    assert!(contains(&seen, b"STARTTLS"));
    assert_no_credentials(&seen);
}

#[tokio::test]
async fn failed_starttls_handshake_fails_without_auth() {
    let (port, server) = test_server::spawn(|mut conn| async move {
        let mut seen = Vec::new();
        send(&mut conn, "220 fake ESMTP\r\n").await;
        line(&mut conn, &mut seen).await;
        send(
            &mut conn,
            "250-fake\r\n250-STARTTLS\r\n250 AUTH PLAIN LOGIN\r\n",
        )
        .await;
        line(&mut conn, &mut seen).await;
        send(&mut conn, "220 go ahead\r\n").await;
        // Answer the TLS hello with plaintext.
        chunk(&mut conn, &mut seen).await;
        send(&mut conn, "this is not TLS\r\n").await;
        rest(conn, seen).await
    })
    .await;
    assert_eq!(run(local(port, Security::StartTls)).await, Trouble::Unsafe);
    assert_no_credentials(&server.await.unwrap());
}

#[tokio::test]
async fn unreachable_server_is_a_network_error() {
    // Bind and drop to get a port nobody listens on.
    let port = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    assert_eq!(run(local(port, Security::Tls)).await, Trouble::Network);
}

// ---- a letter, step by step; without encryption, which `connect` sees to ----

/// Answers each command as `says` tells; what comes after DATA is one more.
async fn hands_in(says: &'static [(&'static str, &'static str)]) -> (Went, String) {
    let (port, server) = test_server::spawn(move |mut conn| async move {
        let mut seen = Vec::new();
        send(&mut conn, "220 fake ESMTP\r\n").await;
        loop {
            let from = seen.len();
            line(&mut conn, &mut seen).await;
            let command = String::from_utf8(seen[from..].to_vec()).unwrap();
            if command.is_empty() {
                return seen;
            }
            let known = says.iter().find(|(c, _)| command.starts_with(c));
            match known.map_or("250 ok\r\n", |s| s.1) {
                "" => return seen,
                says => send(&mut conn, says).await,
            }
            if known.is_some_and(|s| s.1.starts_with("354")) {
                while !seen.ends_with(b"\r\n.\r\n") {
                    line(&mut conn, &mut seen).await;
                }
                match says
                    .iter()
                    .find(|s| s.0 == ".")
                    .map_or("250 ok\r\n", |s| s.1)
                {
                    "" => return seen,
                    says => send(&mut conn, says).await,
                }
            }
        }
    })
    .await;
    let hello = ClientId::Ipv4(Ipv4Addr::LOCALHOST);
    let place = ("127.0.0.1", port);
    let conn = AsyncSmtpConnection::connect_tokio1(place, Some(TIMEOUT), &hello, None, None);
    let mut conn = conn.await.unwrap();
    let mail = Built {
        raw: b"Subject: x\r\n\r\n.allein\r\n".to_vec(),
        message_id: "<a@example.com>".into(),
        from: "user@example.com".into(),
        to: vec!["a@example.net".into(), "b@example.net".into()],
    };
    let went = hand_in(&mut conn, &mail).await;
    drop(conn);
    (went, String::from_utf8(server.await.unwrap()).unwrap())
}

#[tokio::test]
async fn it_is_out_only_when_the_server_says_so() {
    let (went, seen) = hands_in(&[("DATA", "354 go\r\n")]).await;
    assert_eq!(went, Went::Out);
    assert!(seen.starts_with("EHLO [127.0.0.1]\r\n"), "{seen}");
    assert!(seen.contains("RCPT TO:<a@example.net>\r\nRCPT TO:<b@example.net>\r\nDATA\r\n"));
    // A line that begins with a dot does not end the mail.
    assert!(seen.contains("\r\n\r\n..allein\r\n.\r\n"));
}

#[tokio::test]
async fn before_the_end_of_the_mail_it_certainly_is_not() {
    for (says, why) in [
        (&[("MAIL", "550 no\r\n")][..], Refusal::Sender),
        (&[("RCPT TO:<b", "550 no such user\r\n")], Refusal::Receiver),
        (&[("RCPT TO:<b", "451 later\r\n")], Refusal::Later),
        (&[("DATA", "554 no\r\n")], Refusal::Mail),
        (
            &[("DATA", "354 go\r\n"), (".", "552 too large\r\n")],
            Refusal::Mail,
        ),
    ] {
        assert_eq!(hands_in(says).await.0, Went::Not(why));
    }
    let (went, seen) = hands_in(&[("DATA", "")]).await;
    assert!(matches!(went, Went::Not(Refusal::Net(_))), "{went:?}");
    assert!(!seen.contains("Subject"));
}

#[tokio::test]
async fn without_an_answer_to_the_end_nobody_knows() {
    let (went, _) = hands_in(&[("DATA", "354 go\r\n"), (".", "")]).await;
    assert_eq!(went, Went::Unsure);
}

#[test]
fn a_refusal_survives_the_database() {
    for (why, word) in WORDS {
        assert_eq!((Refusal::named(why.word()), why.word()), (Some(why), word));
    }
    assert_eq!(Refusal::named(""), None);
}
