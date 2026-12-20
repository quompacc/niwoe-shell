//! Restart and switch off from the login, through elogind: `loginctl
//! reboot` and `loginctl poweroff` ask logind over D-Bus, and polkit
//! allows it for the active local session (the greeter's). A short-lived
//! thread waits for loginctl and logs a refusal; nothing blocks the login.

use std::process::Command;

use crate::view::Power;

pub fn request(power: Power) {
    let verb = match power {
        Power::Reboot => "reboot",
        Power::PowerOff => "poweroff",
    };
    tracing::info!(verb, "power action requested");
    let child = Command::new("loginctl").arg(verb).spawn();
    let mut child = match child {
        Ok(child) => child,
        Err(error) => {
            tracing::error!(%error, "loginctl not started");
            return;
        }
    };
    let waiter = std::thread::Builder::new()
        .name("niwoe-greeter-power".into())
        .spawn(move || match child.wait() {
            Ok(status) if status.success() => {}
            Ok(status) => tracing::error!(%status, verb, "loginctl refused"),
            Err(error) => tracing::error!(%error, verb, "loginctl lost"),
        });
    if let Err(error) = waiter {
        tracing::warn!(%error, "no thread to wait for loginctl");
    }
}
