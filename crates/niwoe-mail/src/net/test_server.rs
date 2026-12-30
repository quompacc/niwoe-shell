//! A server for tests that follows a script.

use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

/// The password every test uses; it must never show up on the wire.
pub const PASSWORD: &str = "Marker-Passwort-7731";

pub fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

/// Accepts one connection, runs `script` on it and returns everything the
/// client sent.
pub async fn spawn<F, Fut>(script: F) -> (u16, JoinHandle<Vec<u8>>)
where
    F: FnOnce(BufReader<TcpStream>) -> Fut + Send + 'static,
    Fut: std::future::Future<Output = Vec<u8>> + Send,
{
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = tokio::spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        script(BufReader::new(socket)).await
    });
    (port, handle)
}

pub async fn send(conn: &mut BufReader<TcpStream>, text: &str) {
    conn.get_mut().write_all(text.as_bytes()).await.unwrap();
}

/// Reads one line from the client and records it.
pub async fn line(conn: &mut BufReader<TcpStream>, seen: &mut Vec<u8>) {
    let mut line = String::new();
    let _ = tokio::time::timeout(Duration::from_secs(5), conn.read_line(&mut line)).await;
    seen.extend_from_slice(line.as_bytes());
}

/// Reads whatever the client sends next (e.g. a TLS hello) and records it.
pub async fn chunk(conn: &mut BufReader<TcpStream>, seen: &mut Vec<u8>) {
    let mut buf = [0u8; 4096];
    if let Ok(Ok(n)) = tokio::time::timeout(Duration::from_secs(5), conn.read(&mut buf)).await {
        seen.extend_from_slice(&buf[..n]);
    }
}

/// Records the rest until the client closes the connection.
pub async fn rest(mut conn: BufReader<TcpStream>, mut seen: Vec<u8>) -> Vec<u8> {
    let mut buf = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(5), conn.read_to_end(&mut buf)).await;
    seen.extend_from_slice(&buf);
    seen
}
