//! Privileged system power requests through logind (elogind on Void).
//!
//! A request creates one short-lived worker thread because zbus is async while
//! the shell event loop is calloop-based. There is no timer or idle polling.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SystemPowerAction {
    PowerOff,
    Reboot,
    Suspend,
}

pub(crate) fn request(action: SystemPowerAction) -> bool {
    std::thread::Builder::new()
        .name("niwoe-system-power".to_string())
        .spawn(move || {
            let runtime = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(runtime) => runtime,
                Err(error) => {
                    tracing::warn!(%error, ?action, "system power runtime creation failed");
                    return;
                }
            };

            if let Err(error) = runtime.block_on(request_logind(action)) {
                tracing::warn!(%error, ?action, "system power request failed");
            }
        })
        .is_ok()
}

#[zbus::proxy(
    interface = "org.freedesktop.login1.Manager",
    default_service = "org.freedesktop.login1",
    default_path = "/org/freedesktop/login1"
)]
trait LoginManager {
    fn power_off(&self, interactive: bool) -> zbus::Result<()>;
    fn reboot(&self, interactive: bool) -> zbus::Result<()>;
    fn suspend(&self, interactive: bool) -> zbus::Result<()>;
}

async fn request_logind(action: SystemPowerAction) -> zbus::Result<()> {
    let connection = zbus::Connection::system().await?;
    let manager = LoginManagerProxy::new(&connection).await?;
    let interactive = true;
    match action {
        SystemPowerAction::PowerOff => manager.power_off(interactive).await,
        SystemPowerAction::Reboot => manager.reboot(interactive).await,
        SystemPowerAction::Suspend => manager.suspend(interactive).await,
    }
}
