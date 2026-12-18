//! Keeps the panel's network status current without polling.
//!
//! `nmcli monitor` wakes the event loop on every NetworkManager change. Only
//! while the quick-settings popup is open, which shows Wi-Fi signal strength,
//! the tick refreshes every few seconds as well.

use std::time::{Duration, Instant};

use smithay_client_toolkit::reexports::calloop::{ping::make_ping, EventLoop};
use wayland_client::QueueHandle;

use crate::wayland::{NiwoeShell, RepaintReason};

/// Refresh interval while the quick-settings popup is open.
pub(crate) const POPUP_REFRESH: Duration = Duration::from_secs(2);

pub(crate) fn insert_source(
    event_loop: &mut EventLoop<'_, NiwoeShell>,
    qh: QueueHandle<NiwoeShell>,
) -> Result<(), Box<dyn std::error::Error>> {
    let (ping, source) = make_ping()?;
    event_loop
        .handle()
        .insert_source(source, move |_, _, shell| shell.refresh_network(&qh))?;
    // Read the state once at start, then on every change.
    ping.ping();
    crate::network::monitor::spawn(move || ping.ping());
    Ok(())
}

impl NiwoeShell {
    pub(crate) fn refresh_network(&mut self, qh: &QueueHandle<Self>) {
        self.network_polled_at = Instant::now();
        let previous = self.network_controller.state().clone();
        let current = self.network_controller.poll().clone();
        if current != previous {
            self.draw_panel(qh, RepaintReason::Ipc);
            if self.network_popup_open {
                self.draw_network_popup(qh, RepaintReason::Ipc);
            }
        }
    }
}
