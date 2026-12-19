//! Keeps the panel's network status current without polling.
//!
//! `nmcli monitor` wakes the event loop on every NetworkManager change, and
//! the status menu asks once when it opens. The state is read on a worker,
//! never on the event loop; reads that arrive while one runs fold into a
//! single follow-up read.

use std::sync::mpsc::{self, Receiver, Sender};

use smithay_client_toolkit::reexports::calloop::{ping::make_ping, EventLoop};
use wayland_client::QueueHandle;

use crate::network::NetworkState;
use crate::wayland::{NiwoeShell, RepaintReason};

/// At most one read runs; requests during it fold into one more.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ReadGate {
    running: bool,
    again: bool,
}

impl ReadGate {
    /// True when a read should start now.
    pub(crate) fn request(&mut self) -> bool {
        if self.running {
            self.again = true;
            return false;
        }
        self.running = true;
        true
    }

    /// A read finished; true when another should start right away.
    pub(crate) fn finished(&mut self) -> bool {
        if self.again {
            self.again = false;
            return true;
        }
        self.running = false;
        false
    }
}

pub(crate) struct NetworkReads {
    gate: ReadGate,
    tx: Sender<Option<NetworkState>>,
    rx: Receiver<Option<NetworkState>>,
}

impl Default for NetworkReads {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            gate: ReadGate::default(),
            tx,
            rx,
        }
    }
}

fn spawn_read(tx: Sender<Option<NetworkState>>) {
    let worker_tx = tx.clone();
    let spawned = std::thread::Builder::new()
        .name("network-read".into())
        .spawn(move || {
            // A read that panics still reports, so the gate never waits
            // for it forever.
            let state = std::panic::catch_unwind(crate::network::read_state).ok();
            let _ = worker_tx.send(state);
            crate::wake::wake();
        });
    if let Err(error) = spawned {
        tracing::warn!("network read thread not started: {error}");
        let _ = tx.send(None);
        crate::wake::wake();
    }
}

pub(crate) fn insert_source(
    event_loop: &mut EventLoop<'_, NiwoeShell>,
    qh: QueueHandle<NiwoeShell>,
) -> Result<(), Box<dyn std::error::Error>> {
    let (ping, source) = make_ping()?;
    event_loop
        .handle()
        .insert_source(source, move |_, _, shell| shell.network_changed(&qh))?;
    // Read the state once at start, then on every change.
    ping.ping();
    crate::network::monitor::spawn(move || ping.ping());
    Ok(())
}

impl NiwoeShell {
    /// NetworkManager reported a change.
    fn network_changed(&mut self, _qh: &QueueHandle<Self>) {
        self.request_network_read();
        // Any change may touch the profile and Wi-Fi lists, even one the
        // panel summary does not show. They are read on a worker that
        // skips a request while one is running.
        self.refresh_settings_page_if_open(crate::settings_view::SettingsCategory::Network);
        if self.shared_popup.is_network() {
            self.request_settings_refresh(crate::settings_view::SettingsCategory::Network);
        }
    }

    /// Read the network state on a worker; the result arrives as a wake.
    pub(crate) fn request_network_read(&mut self) {
        if self.network_reads.gate.request() {
            spawn_read(self.network_reads.tx.clone());
        }
    }

    /// Apply a finished read and repaint only when the state changed.
    pub(crate) fn poll_network_read(&mut self, qh: &QueueHandle<Self>) {
        let mut changed = false;
        let mut finished = false;
        while let Ok(state) = self.network_reads.rx.try_recv() {
            if let Some(state) = state {
                changed |= self.network_controller.apply(state);
            }
            finished = true;
        }
        if finished && self.network_reads.gate.finished() {
            spawn_read(self.network_reads.tx.clone());
        }
        if changed {
            self.draw_panel(qh, RepaintReason::Ipc);
            if self.shared_popup.is_network() {
                self.draw_network_popup(qh, RepaintReason::Ipc);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ReadGate;

    #[test]
    fn one_read_runs_and_requests_during_it_fold_into_one_more() {
        let mut gate = ReadGate::default();
        assert!(gate.request());
        assert!(!gate.request());
        assert!(!gate.request());
        assert!(gate.finished(), "one follow-up read");
        assert!(!gate.finished(), "then idle");
        assert!(gate.request(), "a new request starts at once");
    }

    #[test]
    fn a_read_without_requests_meanwhile_leaves_the_gate_idle() {
        let mut gate = ReadGate::default();
        assert!(gate.request());
        assert!(!gate.finished());
        assert_eq!(gate, ReadGate::default());
    }
}
