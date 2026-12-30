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
