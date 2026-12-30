//! Handing mail over: connect, encrypt, log in, send, say goodbye.
//!
//! lettre could do it in one call, but its error does not say how far it
//! got. Here every step is one of its own, so a letter is out, or certainly
//! not, or it is said that nobody knows.

use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use lettre::transport::smtp::authentication::{Credentials, Mechanism};
use lettre::transport::smtp::client::{AsyncSmtpConnection, TlsParameters};
use lettre::transport::smtp::commands::{Data, Mail, Rcpt};
use lettre::transport::smtp::extension::ClientId;
use lettre::transport::smtp::response::Severity;
use lettre::transport::smtp::Error;
use lettre::Address;

use super::tls::{self, within, TIMEOUT};
use super::Trouble;
use crate::letter::Built;
use crate::server::{Security, Server};

/// Why a letter certainly did not go out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Net(Trouble),
    /// The server does not take mail for one of the receivers; then nobody
    /// gets it.
    Receiver,
    /// The server does not take mail from this sender.
    Sender,
    /// The server does not want this mail.
    Mail,
    /// The server is busy or has a limit; later it may work.
    Later,
}

const WORDS: [(Refusal, &str); 11] = [
    (Refusal::Receiver, "receiver"),
    (Refusal::Sender, "sender"),
    (Refusal::Mail, "mail"),
    (Refusal::Later, "later"),
    (Refusal::Net(Trouble::Rejected), "password"),
    (Refusal::Net(Trouble::AppPassword), "app-password"),
    (Refusal::Net(Trouble::Off), "off"),
    (Refusal::Net(Trouble::Unsafe), "unsafe"),
    (Refusal::Net(Trouble::Network), "network"),
    (Refusal::Net(Trouble::Timeout), "timeout"),
    (Refusal::Net(Trouble::Answer), "answer"),
];

impl Refusal {
    /// As it is stored.
    pub fn word(self) -> &'static str {
        WORDS.iter().find(|w| w.0 == self).map_or("", |w| w.1)
    }

    pub fn named(word: &str) -> Option<Refusal> {
        WORDS.iter().find(|w| w.1 == word).map(|w| w.0)
    }
}

/// How sending went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Went {
    Out,
    Not(Refusal),
    /// All of it was written, but no answer came.
    Unsure,
}

/// Log in and leave; nothing is sent.
pub async fn log_in(server: &Server, password: &str) -> Result<(), Trouble> {
    let mut conn = connect(server).await?;
    let done = authenticate(&mut conn, server, password).await;
    let _ = within(TIMEOUT, conn.quit()).await;
    done
}

/// Send one letter, once.
pub async fn send(server: &Server, password: &str, mail: &Built) -> Went {
    let mut conn = match connect(server).await {
        Ok(conn) => conn,
        Err(why) => return Went::Not(Refusal::Net(why)),
    };
    if let Err(why) = authenticate(&mut conn, server, password).await {
        let _ = within(TIMEOUT, conn.abort()).await;
        return Went::Not(Refusal::Net(why));
    }
    let went = hand_in(&mut conn, mail).await;
    match went {
        // It is in; the goodbye may fail.
        Went::Out => drop(within(TIMEOUT, conn.quit()).await),
        Went::Not(_) => drop(within(TIMEOUT, conn.abort()).await),
        Went::Unsure => {}
    }
    went
}

/// Connected and encrypted, or an error: a server without STARTTLS, a
/// failed handshake and bytes slipped in before it are no way around.
async fn connect(server: &Server) -> Result<AsyncSmtpConnection, Trouble> {
    let tls = TlsParameters::new_rustls(server.host.clone()).map_err(|_| Trouble::Unsafe)?;
    // The computer's name is nobody's business.
    let hello = ClientId::Ipv4(Ipv4Addr::LOCALHOST);
    let at_once = (server.security == Security::Tls).then(|| tls.clone());
    let place = (server.host.as_str(), server.port);
    let limit = Some(TIMEOUT);
    let conn = AsyncSmtpConnection::connect_tokio1(place, limit, &hello, at_once, None);
    let conn = within(TIMEOUT * 2, conn).await?;
    let mut conn = conn.map_err(|e| trouble(&e))?;
    if server.security == Security::StartTls {
        if !conn.can_starttls() {
            conn.abort().await;
            return Err(Trouble::Unsafe);
        }
        let secured = within(TIMEOUT * 2, conn.starttls(tls, &hello)).await?;
        secured.map_err(|_| Trouble::Unsafe)?;
    }
    if !conn.is_encrypted() {
        conn.abort().await;
        return Err(Trouble::Unsafe);
    }
    Ok(conn)
}

/// Only for what [`connect`] gave: the password goes over it.
async fn authenticate(
    conn: &mut AsyncSmtpConnection,
    server: &Server,
    password: &str,
) -> Result<(), Trouble> {
    let who = Credentials::new(server.user.clone(), password.to_owned());
    let ways = [Mechanism::Plain, Mechanism::Login];
    let done = within(TIMEOUT, conn.auth(&ways, &who)).await?;
    done.map(drop).map_err(|e| trouble(&e))
}

fn refusal(error: &Error, step: Refusal) -> Went {
    Went::Not(match error.status().map(u16::from) {
        Some(400..=499) => Refusal::Later,
        Some(_) => step,
        None => Refusal::Net(trouble(error)),
    })
}

async fn hand_in(conn: &mut AsyncSmtpConnection, mail: &Built) -> Went {
    let from = mail.from.parse::<Address>();
    let to: Result<Vec<Address>, _> = mail.to.iter().map(|a| a.parse()).collect();
    let (Ok(from), Ok(to)) = (from, to) else {
        return Went::Not(Refusal::Receiver);
    };
    let sender = Mail::new(Some(from), Vec::new()).to_string();
    let mut steps = vec![(sender, Refusal::Sender)];
    steps.extend(
        to.into_iter()
            .map(|a| (Rcpt::new(a, Vec::new()).to_string(), Refusal::Receiver)),
    );
    for (command, step) in steps {
        match within(TIMEOUT, conn.command(command)).await {
            Err(why) => return Went::Not(Refusal::Net(why)),
            Ok(Err(error)) => return refusal(&error, step),
            Ok(Ok(_)) => {}
        }
    }
    match within(TIMEOUT, conn.command(Data)).await {
        Err(why) => return Went::Not(Refusal::Net(why)),
        Ok(Err(error)) => return refusal(&error, Refusal::Mail),
        Ok(Ok(answer)) if answer.code().severity != Severity::PositiveIntermediate => {
            return Went::Not(Refusal::Net(Trouble::Answer));
        }
        Ok(Ok(_)) => {}
    }
    // The end of the mail is written only after all parts are, and lettre
    // asks for one more part before that: from then on it may be out.
    let whole = AtomicBool::new(false);
    let mut parts = mail.raw.chunks(64 << 10);
    let parts = std::iter::from_fn(|| {
        let next = parts.next();
        whole.store(next.is_none(), Ordering::Relaxed);
        next
    });
    // At least 20 kB in a second.
    let limit = TIMEOUT * 4 + Duration::from_secs(mail.raw.len() as u64 / 20_000);
    let answer = tokio::time::timeout(limit, conn.message_iter(parts)).await;
    match answer {
        Ok(Ok(answer)) if answer.code().severity == Severity::PositiveCompletion => Went::Out,
        Ok(Err(error)) if error.status().is_some() => refusal(&error, Refusal::Mail),
        _ if whole.load(Ordering::Relaxed) => Went::Unsure,
        _ => Went::Not(Refusal::Net(Trouble::Network)),
    }
}

fn trouble(error: &Error) -> Trouble {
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
