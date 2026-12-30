//! Encryption, limits of time, and how much a server may send.

use std::future::Future;
use std::io;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;

use rustls_platform_verifier::BuilderVerifierExt;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio_rustls::rustls::{self, crypto::CryptoProvider, ClientConfig};
use tokio_rustls::TlsConnector;

use super::Trouble;

/// For connecting and for every exchange with a server.
pub const TIMEOUT: Duration = Duration::from_secs(15);

/// TLS 1.2 and 1.3, chain and name of the certificate checked against the
/// system's store.
pub fn connector() -> Result<TlsConnector, Trouble> {
    let builder = ClientConfig::builder_with_provider(Arc::new(provider()))
        .with_protocol_versions(&[&rustls::version::TLS13, &rustls::version::TLS12])
        .and_then(|b| b.with_platform_verifier());
    let config = builder.map_err(|_| Trouble::Unsafe)?.with_no_client_auth();
    Ok(TlsConnector::from(Arc::new(config)))
}

/// rustls calls ring old, as it has no key exchange against quantum
/// computers; the other one needs CMake. The mail library uses ring too.
#[allow(deprecated)]
pub fn provider() -> CryptoProvider {
    rustls::crypto::ring::default_provider()
}

pub async fn within<F: Future>(limit: Duration, step: F) -> Result<F::Output, Trouble> {
    let done = tokio::time::timeout(limit, step).await;
    done.map_err(|_| Trouble::Timeout)
}

pub fn trouble(error: &io::Error) -> Trouble {
    match error.get_ref() {
        Some(inner) if inner.is::<rustls::Error>() => Trouble::Unsafe,
        Some(inner) if inner.is::<TooMuch>() => Trouble::Answer,
        _ if error.kind() == io::ErrorKind::TimedOut => Trouble::Timeout,
        _ => Trouble::Network,
    }
}

/// Whether encryption is somewhere among the causes of `error`.
pub fn is_cause(error: &(dyn std::error::Error + 'static)) -> bool {
    std::iter::successors(Some(error), |e| e.source()).any(|e| {
        let io = e.downcast_ref::<io::Error>().and_then(|io| io.get_ref());
        e.is::<rustls::Error>() || io.is_some_and(|inner| inner.is::<rustls::Error>())
    })
}

/// The server sent more than it may.
#[derive(Debug)]
pub struct TooMuch;

impl std::fmt::Display for TooMuch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the server sent too much")
    }
}

impl std::error::Error for TooMuch {}

/// A stream that fails once the server has sent more than it may, so that
/// none can fill the memory.
#[derive(Debug)]
pub struct Capped<S> {
    inner: S,
    left: usize,
}

impl<S> Capped<S> {
    pub fn new(inner: S, left: usize) -> Self {
        Self { inner, left }
    }

    /// It may send this much from now on.
    pub fn allow(&mut self, left: usize) {
        self.left = left;
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for Capped<S> {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        if buf.remaining() == 0 {
            return Poll::Ready(Ok(()));
        }
        // One byte more than allowed tells "too much" from the end.
        let mut chunk = [0u8; 8192];
        let limit = chunk
            .len()
            .min(this.left.saturating_add(1))
            .min(buf.remaining());
        let mut part = ReadBuf::new(&mut chunk[..limit]);
        std::task::ready!(Pin::new(&mut this.inner).poll_read(cx, &mut part))?;
        let filled = part.filled();
        if filled.len() > this.left {
            return Poll::Ready(Err(io::Error::other(TooMuch)));
        }
        this.left -= filled.len();
        buf.put_slice(filled);
        Poll::Ready(Ok(()))
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for Capped<S> {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.get_mut().inner).poll_write(cx, buf)
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().inner).poll_flush(cx)
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().inner).poll_shutdown(cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncReadExt;

    #[tokio::test]
    async fn a_server_cannot_fill_the_memory() {
        let mut out = Vec::new();
        let mut fits = Capped::new(&b"12345"[..], 5);
        assert_eq!(fits.read_to_end(&mut out).await.unwrap(), 5);
        let mut more = Capped::new(&b"123456"[..], 5);
        let error = more.read_to_end(&mut Vec::new()).await.unwrap_err();
        assert_eq!(trouble(&error), Trouble::Answer);
    }

    #[test]
    fn errors_are_told_apart() {
        let of = |e: io::Error| trouble(&e);
        assert_eq!(
            of(io::ErrorKind::ConnectionRefused.into()),
            Trouble::Network
        );
        assert_eq!(of(io::ErrorKind::TimedOut.into()), Trouble::Timeout);
        let tls = io::Error::other(rustls::Error::DecryptError);
        assert!(is_cause(&tls));
        assert_eq!(of(tls), Trouble::Unsafe);
    }
}
