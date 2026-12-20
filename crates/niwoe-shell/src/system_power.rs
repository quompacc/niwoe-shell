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
    fn can_suspend(&self) -> zbus::Result<String>;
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

/// What the session menus may offer, read on a worker when the shell starts
/// and when the status menu opens.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SessionAbilities {
    /// logind answers `CanSuspend` with "yes" or "challenge" (polkit asks).
    /// Unknown until read, and when logind does not answer: then hidden.
    pub can_suspend: bool,
    pub restart: Option<crate::restart_required::RestartNeed>,
}

impl SessionAbilities {
    /// Blocking: logind over D-Bus and a few directory entries.
    pub(crate) fn read() -> Self {
        let can_suspend = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .ok()
            .and_then(|runtime| runtime.block_on(query_can_suspend()).ok())
            .is_some_and(|answer| suspend_offered(&answer));
        Self {
            can_suspend,
            restart: crate::restart_required::detect(),
        }
    }
}

async fn query_can_suspend() -> zbus::Result<String> {
    let connection = zbus::Connection::system().await?;
    LoginManagerProxy::new(&connection)
        .await?
        .can_suspend()
        .await
}

/// "na" (not supported) and "no" (not allowed) hide the action.
fn suspend_offered(answer: &str) -> bool {
    matches!(answer, "yes" | "challenge")
}

#[cfg(test)]
mod tests {
    #[test]
    fn suspend_is_offered_only_when_logind_allows_it() {
        assert!(super::suspend_offered("yes"));
        assert!(super::suspend_offered("challenge"));
        assert!(!super::suspend_offered("no"));
        assert!(!super::suspend_offered("na"));
        assert!(!super::suspend_offered(""));
    }
}
