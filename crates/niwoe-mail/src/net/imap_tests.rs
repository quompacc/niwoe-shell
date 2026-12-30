use super::*;
use crate::net::test_server::{self, chunk, contains, line, rest, send, PASSWORD};
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio_rustls::rustls::client::danger::{
    HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier,
};
use tokio_rustls::rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer, UnixTime};
use tokio_rustls::rustls::{
    ClientConfig, DigitallySignedStruct, Error, ServerConfig, SignatureScheme,
};
use tokio_rustls::TlsAcceptor;

fn local(port: u16, security: Security) -> Server {
    Server {
        host: "127.0.0.1".into(),
        port,
        security,
        user: "user@example.com".into(),
    }
}

fn no_secret(seen: &[u8]) {
    assert!(!contains(seen, PASSWORD.as_bytes()));
    assert!(!contains(seen, b"LOGIN"));
    assert!(!contains(seen, b"user@example.com"));
}

/// Self-signed for 127.0.0.1 and localhost, valid until 2126.
fn acceptor() -> TlsAcceptor {
    let cert = include_bytes!("../../testdata/self-signed-cert.der");
    let key = include_bytes!("../../testdata/self-signed-key.der");
    let config = ServerConfig::builder_with_provider(Arc::new(tls::provider()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(
            vec![CertificateDer::from(cert.to_vec())],
            PrivatePkcs8KeyDer::from(key.to_vec()).into(),
        )
        .unwrap();
    TlsAcceptor::from(Arc::new(config))
}

/// Trusts the test's certificate; the program has no such thing.
#[derive(Debug)]
struct Trusts;

impl ServerCertVerifier for Trusts {
    fn verify_server_cert(
        &self,
        end: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        assert_eq!(
            end.as_ref(),
            include_bytes!("../../testdata/self-signed-cert.der")
        );
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn verify_tls13_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        let algorithms = tls::provider().signature_verification_algorithms;
        algorithms.supported_schemes()
    }
}

fn trusting() -> TlsConnector {
    let config = ClientConfig::builder_with_provider(Arc::new(tls::provider()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(Trusts))
        .with_no_client_auth();
    TlsConnector::from(Arc::new(config))
}

/// The texts as `async-imap` hands them over.
#[test]
fn a_refusal_says_what_to_do() {
    let google = "Application-specific password required: https://support.google.com/x (Failure)";
    for (text, meant) in [
        (
            "[AUTHENTICATIONFAILED] Invalid credentials",
            Trouble::Rejected,
        ),
        (google, Trouble::AppPassword),
        ("Your account is not enabled for IMAP use.", Trouble::Off),
        ("[UNAVAILABLE] Temporary failure", Trouble::Answer),
        ("", Trouble::Rejected),
    ] {
        assert_eq!(refused(text), meant, "{text}");
    }
}

#[tokio::test]
async fn a_server_without_encryption_learns_nothing() {
    let (port, server) = test_server::spawn(|mut conn| async move {
        send(&mut conn, "* OK [CAPABILITY IMAP4rev1] ready\r\n").await;
        rest(conn, Vec::new()).await
    })
    .await;
    let error = folders(&local(port, Security::Tls), PASSWORD).await;
    assert_eq!(error, Err(Trouble::Unsafe));
    no_secret(&server.await.unwrap());
}

#[tokio::test]
async fn an_unknown_certificate_is_refused_both_ways() {
    for security in [Security::Tls, Security::StartTls] {
        let (port, server) = test_server::spawn(move |mut conn| async move {
            if security == Security::StartTls {
                send(&mut conn, "* OK ready\r\n").await;
                line(&mut conn, &mut Vec::new()).await;
                send(&mut conn, "n1 OK go ahead\r\n").await;
            }
            let accepted = acceptor().accept(conn.into_inner()).await;
            vec![u8::from(accepted.is_ok())]
        })
        .await;
        let error = folders(&local(port, security), PASSWORD).await;
        assert_eq!(error, Err(Trouble::Unsafe));
        assert_eq!(server.await.unwrap(), [0]);
    }
}

#[tokio::test]
async fn starttls_refused_or_disturbed_learns_nothing() {
    for (greeting, answer) in [
        ("* PREAUTH welcome\r\n", ""),
        ("* BYE\r\n", ""),
        ("* OK ready\r\n", "n1 BAD unknown\r\n"),
        ("* OK ready\r\n", "n1 NO\r\n"),
        // An answer slipped in before the handshake.
        ("* OK ready\r\n", "n1 OK go ahead\r\nn2 OK logged in\r\n"),
    ] {
        let (port, server) = test_server::spawn(move |mut conn| async move {
            let mut seen = Vec::new();
            send(&mut conn, greeting).await;
            line(&mut conn, &mut seen).await;
            // It may have hung up already.
            let _ = conn.get_mut().write_all(answer.as_bytes()).await;
            chunk(&mut conn, &mut seen).await;
            rest(conn, seen).await
        })
        .await;
        let error = folders(&local(port, Security::StartTls), PASSWORD).await;
        assert_eq!(error, Err(Trouble::Unsafe), "{greeting}{answer}");
        no_secret(&server.await.unwrap());
    }
}

#[tokio::test]
async fn after_starttls_the_login_goes_encrypted() {
    let (port, server) = test_server::spawn(|mut conn| async move {
        let mut clear = Vec::new();
        send(&mut conn, "* OK ready\r\n").await;
        line(&mut conn, &mut clear).await;
        assert_eq!(clear, b"n1 STARTTLS\r\n");
        send(&mut conn, "n1 OK go ahead\r\n").await;
        let mut safe = BufReader::new(acceptor().accept(conn.into_inner()).await.unwrap());
        let mut said = String::new();
        safe.read_line(&mut said).await.unwrap();
        let tag = said.split(' ').next().unwrap();
        let done = format!("{tag} OK logged in\r\n");
        safe.get_mut().write_all(done.as_bytes()).await.unwrap();
        said.into_bytes()
    })
    .await;
    let server_at = local(port, Security::StartTls);
    let client = connect(&server_at, trusting()).await.unwrap();
    log_in(client, &server_at.user, PASSWORD).await.unwrap();
    assert!(contains(&server.await.unwrap(), PASSWORD.as_bytes()));
}

/// A whole visit to a server that answers every command.
#[tokio::test]
async fn a_visit_brings_the_folders_and_ends_politely() {
    let (port, server) = test_server::spawn(|conn| async move {
        let mut safe = BufReader::new(acceptor().accept(conn.into_inner()).await.unwrap());
        let greeting = b"* OK ready\r\n";
        safe.get_mut().write_all(greeting).await.unwrap();
        let mut seen = String::new();
        loop {
            let mut said = String::new();
            if safe.read_line(&mut said).await.unwrap_or(0) == 0 {
                return seen.into_bytes();
            }
            let mut words = said.split_whitespace();
            let (tag, what) = (words.next().unwrap(), words.next().unwrap());
            let more = match what {
                "CAPABILITY" => "* CAPABILITY IMAP4rev1\r\n",
                "LIST" => concat!(
                    "* LIST (\\HasNoChildren) \"/\" INBOX\r\n",
                    "* LIST (\\Noselect) \"/\" \"[Gmail]\"\r\n",
                    "* LIST (\\Drafts) \"/\" \"Entw&APw-rfe\"\r\n",
                ),
                "LOGOUT" => "* BYE\r\n",
                _ => "",
            };
            let answer = format!("{more}{tag} OK done\r\n");
            safe.get_mut().write_all(answer.as_bytes()).await.unwrap();
            seen.push_str(what);
            seen.push(' ');
        }
    })
    .await;
    let found = folders_over(&local(port, Security::Tls), PASSWORD, trusting()).await;
    let names: Vec<_> = found.unwrap().into_iter().map(|f| f.name).collect();
    assert_eq!(names, ["INBOX", "Entwürfe"]);
    assert_eq!(server.await.unwrap(), b"LOGIN CAPABILITY LIST LOGOUT ");
}

/// TLS as in the program and the greeting; no login.
#[tokio::test]
#[ignore = "contacts real servers; run by hand"]
async fn real_servers_greet() {
    use crate::{address::Address, providers::known};
    for domain in [
        "gmx.de",
        "gmail.com",
        "icloud.com",
        "ik.me",
        "ionos.de",
        "tim.it",
    ] {
        let address = Address::parse(&format!("niemand@{domain}")).unwrap();
        let server = known(&address).unwrap().imap;
        let greeted = connect(&server, tls::connector().unwrap()).await;
        println!("{} {:?}: {:?}", server.host, server.security, greeted.err());
    }
}
