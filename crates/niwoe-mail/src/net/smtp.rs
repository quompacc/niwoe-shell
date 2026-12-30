//! Handing mail over: connect, encrypt, log in, say goodbye.

use lettre::transport::smtp::authentication::{Credentials, Mechanism};
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::{AsyncSmtpTransport, Tokio1Executor};

use super::tls::{self, within, TIMEOUT};
use super::Trouble;
use crate::server::{Security, Server};

/// Log in and leave; nothing is sent.
///
/// lettre says the password only after `connect` came back, so after the
/// encryption: with `Required` a server without STARTTLS, a failed
/// handshake and bytes slipped in before it are errors, not a way around.
pub async fn log_in(server: &Server, password: &str) -> Result<(), Trouble> {
    let tls = TlsParameters::new_rustls(server.host.clone()).map_err(|_| Trouble::Unsafe)?;
    let tls = match server.security {
        Security::Tls => Tls::Wrapper(tls),
        Security::StartTls => Tls::Required(tls),
    };
    // "Dangerous" only means that `.tls()` has to follow.
    let transport: AsyncSmtpTransport<Tokio1Executor> =
        AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&server.host)
            .port(server.port)
            .tls(tls)
            .timeout(Some(TIMEOUT))
            .credentials(Credentials::new(server.user.clone(), password.to_owned()))
            .authentication(vec![Mechanism::Plain, Mechanism::Login])
            .build();
    // Every step has its limit; this one is for all of them.
    match within(TIMEOUT * 3, transport.test_connection()).await? {
        Ok(true) => Ok(()),
        Ok(false) => Err(Trouble::Answer),
        Err(error) => Err(trouble(&error)),
    }
}

fn trouble(error: &lettre::transport::smtp::Error) -> Trouble {
    if let Some(code) = error.status() {
        return match u16::from(code) {
            535 => Trouble::Rejected,
            // Gmail: "Application-specific password required".
            534 => Trouble::AppPassword,
            _ => Trouble::Answer,
        };
    }
    let odd = error.is_client() || error.is_response();
    if error.is_timeout() {
        Trouble::Timeout
    } else if error.is_tls() || tls::is_cause(error) {
        Trouble::Unsafe
    } else if odd && error.to_string().contains("STARTTLS") {
        // lettre's own words: not offered, or something behind the answer.
        Trouble::Unsafe
    } else if odd || error.is_transport_shutdown() {
        Trouble::Answer
    } else {
        Trouble::Network
    }
}

#[cfg(test)]
#[path = "smtp_tests.rs"]
mod tests;
