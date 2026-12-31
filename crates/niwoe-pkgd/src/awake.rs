//! Keeps the computer awake while packages change: asleep, an update would
//! stand still half done. Switching off stays the user's decision.

use zbus::zvariant::OwnedFd;

#[zbus::proxy(
    interface = "org.freedesktop.login1.Manager",
    default_service = "org.freedesktop.login1",
    default_path = "/org/freedesktop/login1"
)]
trait LoginManager {
    fn inhibit(&self, what: &str, who: &str, why: &str, mode: &str) -> zbus::Result<OwnedFd>;
}

/// Until this is dropped the computer does not go to sleep by itself. `None`
/// when logind does not answer: the work goes on all the same.
pub fn hold() -> Option<OwnedFd> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .ok()?;
    let ask = async {
        let bus = zbus::Connection::system().await?;
        let logind = LoginManagerProxy::new(&bus).await?;
        logind
            .inhibit("sleep", "NIWOE", "Packages are being changed", "block")
            .await
    };
    let limit = std::time::Duration::from_secs(3);
    let answer = runtime.block_on(async { tokio::time::timeout(limit, ask).await });
    match answer {
        Ok(Ok(fd)) => Some(fd),
        Ok(Err(error)) => {
            tracing::warn!(%error, "the computer may fall asleep meanwhile");
            None
        }
        Err(_) => {
            tracing::warn!("logind does not answer; the computer may fall asleep meanwhile");
            None
        }
    }
}
