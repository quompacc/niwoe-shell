//! IMAP: connect, log in, list the folders.

use async_imap::imap_proto::{Response, Status};
use async_imap::types::Capability;
use async_imap::{Client, Session};
use futures_util::StreamExt;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_rustls::client::TlsStream;
use tokio_rustls::rustls::pki_types::ServerName;
use tokio_rustls::TlsConnector;

use super::folders::{self, Folder};
use super::tls::{self, within, Capped, TIMEOUT};
use super::Trouble;
use crate::server::{Security, Server};

/// Most bytes one visit may read; a list of folders is far below this.
const MOST: usize = 8 * 1024 * 1024;
/// Longest line before the connection is encrypted.
const LINE: usize = 2048;

/// What a session can run over: TLS, or memory in the tests.
pub trait Io: AsyncRead + AsyncWrite + Unpin + std::fmt::Debug + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + std::fmt::Debug + Send> Io for T {}

pub type Tls = TlsStream<TcpStream>;

/// Log in, list the folders, log out.
pub async fn folders(server: &Server, password: &str) -> Result<Vec<Folder>, Trouble> {
    folders_over(server, password, tls::connector()?).await
}

async fn folders_over(
    server: &Server,
    password: &str,
    connector: TlsConnector,
) -> Result<Vec<Folder>, Trouble> {
    let client = connect(server, connector).await?;
    let mut session = log_in(client, &server.user, password).await?;
    let can = within(TIMEOUT, session.capabilities()).await?;
    let can = can.map_err(|e| trouble(&e))?;
    let rev2 = Capability::Atom("IMAP4rev2".into());
    if !can.has(&Capability::Imap4rev1) && !can.has(&rev2) {
        return Err(Trouble::Answer);
    }
    let folders = within(TIMEOUT, list(&mut session)).await??;
    // The work is done, a failed goodbye changes nothing.
    let _ = within(TIMEOUT, session.logout()).await;
    Ok(folders)
}

/// Connected, encrypted and greeted. Before the encryption stands (with the
/// certificate checked) nothing is said but the wish for it.
pub async fn connect(
    server: &Server,
    connector: TlsConnector,
) -> Result<Client<Capped<Tls>>, Trouble> {
    let name = ServerName::try_from(server.host.clone()).map_err(|_| Trouble::Unsafe)?;
    let place = (server.host.as_str(), server.port);
    let tcp = within(TIMEOUT, TcpStream::connect(place)).await?;
    let mut tcp = tcp.map_err(|e| tls::trouble(&e))?;
    let start = server.security == Security::StartTls;
    if start {
        within(TIMEOUT, ask_for_tls(&mut tcp)).await??;
    }
    let stream = within(TIMEOUT, connector.connect(name, tcp)).await?;
    let stream = stream.map_err(|e| match tls::trouble(&e) {
        Trouble::Timeout => Trouble::Timeout,
        // Whatever breaks the handshake: there is no safe connection.
        _ => Trouble::Unsafe,
    })?;
    let mut client = Client::new(Capped::new(stream, MOST));
    // With STARTTLS the greeting came before.
    if !start {
        greeting(&mut client).await?;
    }
    Ok(client)
}

/// STARTTLS by hand, byte by byte: what somebody slips in behind the answer
/// is then not read as an answer, but breaks the handshake.
async fn ask_for_tls(tcp: &mut TcpStream) -> Result<(), Trouble> {
    // "PREAUTH" would be a session without STARTTLS.
    if !line(tcp).await?.starts_with("* OK") {
        return Err(Trouble::Unsafe);
    }
    let asked = tcp.write_all(b"n1 STARTTLS\r\n").await;
    asked.map_err(|e| tls::trouble(&e))?;
    for _ in 0..16 {
        let said = line(tcp).await?;
        if !said.starts_with("* ") {
            return match said.starts_with("N1 OK") {
                true => Ok(()),
                false => Err(Trouble::Unsafe),
            };
        }
    }
    Err(Trouble::Unsafe)
}

async fn line(tcp: &mut TcpStream) -> Result<String, Trouble> {
    let mut line = Vec::new();
    while line.last() != Some(&b'\n') {
        if line.len() == LINE {
            return Err(Trouble::Unsafe);
        }
        line.push(tcp.read_u8().await.map_err(|e| tls::trouble(&e))?);
    }
    Ok(String::from_utf8_lossy(&line).to_ascii_uppercase())
}

pub async fn greeting<S: Io>(client: &mut Client<Capped<S>>) -> Result<(), Trouble> {
    let said = within(TIMEOUT, client.read_response()).await?;
    let said = said.map_err(|e| tls::trouble(&e))?;
    match said.ok_or(Trouble::Network)?.parsed() {
        Response::Data {
            status: Status::Ok, ..
        } => Ok(()),
        // Goodbye, or logged in without a password.
        _ => Err(Trouble::Answer),
    }
}

pub async fn log_in<S: Io>(
    client: Client<Capped<S>>,
    user: &str,
    password: &str,
) -> Result<Session<Capped<S>>, Trouble> {
    let session = within(TIMEOUT, client.login(user, password)).await?;
    session.map_err(|(e, _)| trouble(&e))
}

async fn list<S: Io>(session: &mut Session<Capped<S>>) -> Result<Vec<Folder>, Trouble> {
    let mut names = session
        .list(Some(""), Some("*"))
        .await
        .map_err(|e| trouble(&e))?;
    let mut all = Vec::new();
    while let Some(name) = names.next().await {
        let name = name.map_err(|e| trouble(&e))?;
        // Read to the end also when there are too many: the connection
        // stays in step.
        if all.len() < folders::MOST {
            all.extend(folders::folder(
                name.name(),
                name.delimiter(),
                name.attributes(),
            ));
        }
    }
    folders::one_each(&mut all);
    folders::by_name(&mut all);
    Ok(all)
}

pub fn trouble(error: &async_imap::error::Error) -> Trouble {
    use async_imap::error::Error;
    match error {
        Error::No(text) => refused(text),
        Error::Io(io) => tls::trouble(io),
        Error::ConnectionLost => Trouble::Network,
        _ => Trouble::Answer,
    }
}

/// What a refused login means. Only well-known words say more than that.
fn refused(text: &str) -> Trouble {
    let text = text.to_ascii_lowercase();
    let says = |words: &[&str]| words.iter().any(|w| text.contains(w));
    if says(&["application-specific password", "app password"]) {
        Trouble::AppPassword
    } else if says(&["not enabled for imap"]) {
        Trouble::Off
    } else if says(&["[unavailable]", "[serverbug]", "[inuse]", "[limit]"]) {
        Trouble::Answer
    } else {
        Trouble::Rejected
    }
}

#[cfg(test)]
#[path = "imap_tests.rs"]
mod tests;
