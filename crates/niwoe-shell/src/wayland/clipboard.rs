//! Reads the clipboard for the history and offers a chosen entry again
//! (`ext-data-control-v1`). Reading and writing go through pipes in short
//! threads, so a program that hangs never stops the shell.
//!
//! On Wayland what was copied is gone when its program ends. While the
//! history is on, the shell then offers the last entry itself; a secret is
//! no entry and stays gone.
use super::NiwoeShell;
use crate::clipboard::{self, Clip, Format, History};
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsFd, AsRawFd, OwnedFd};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use wayland_client::{
    event_created_child, globals::GlobalList, protocol::wl_seat::WlSeat, Connection, Dispatch,
    Proxy, QueueHandle,
};
use wayland_protocols::ext::data_control::v1::client::{
    ext_data_control_device_v1::{self as device, ExtDataControlDeviceV1},
    ext_data_control_manager_v1::{self as manager, ExtDataControlManagerV1},
    ext_data_control_offer_v1::{self as offer, ExtDataControlOfferV1},
    ext_data_control_source_v1::{self as source, ExtDataControlSourceV1},
};

/// The longest a program may take to hand over or take an entry.
const TRANSFER: Duration = Duration::from_secs(10);
/// Transfers at once; more are refused.
const MAX_TRANSFERS: usize = 8;
/// Types of one offer that are looked at.
const MAX_TYPES: usize = 128;

static TRANSFERS: AtomicUsize = AtomicUsize::new(0);

/// The types of an offer, filled before it becomes the selection.
#[derive(Default)]
pub(crate) struct Types(Mutex<Vec<String>>);

/// What a source of the shell hands out.
pub(crate) struct Offered(Arc<[Format]>);

/// What a thread read, with the serial of its selection.
type Done = (u64, Clip);

pub(crate) struct Clipboard {
    manager: Option<ExtDataControlManagerV1>,
    device: Option<ExtDataControlDeviceV1>,
    pub(crate) history: History,
    on: bool,
    /// The offer that is the selection, if another program made it.
    offer: Option<ExtDataControlOfferV1>,
    /// Counts the selections, so a late read is not taken for the newest.
    serial: u64,
    /// The entry the clipboard holds; `None` for a secret or nothing known.
    current: Option<u64>,
    /// The clipboard is empty: its program ended or cleared it.
    empty: bool,
    results: (Sender<Done>, Receiver<Done>),
}

impl Clipboard {
    pub(crate) fn bind(globals: &GlobalList, qh: &QueueHandle<NiwoeShell>, on: bool) -> Self {
        let manager = globals.bind(qh, 1..=1, ()).ok();
        if manager.is_none() {
            tracing::warn!("no ext-data-control: no clipboard history");
        }
        Self {
            manager,
            device: None,
            history: History::default(),
            on,
            offer: None,
            serial: 0,
            current: None,
            empty: true,
            results: channel(),
        }
    }

    pub(crate) fn on(&self) -> bool {
        self.on
    }

    /// Follows the clipboard of the first seat.
    pub(crate) fn follow(&mut self, seat: &WlSeat, qh: &QueueHandle<NiwoeShell>) {
        if let (Some(manager), None) = (&self.manager, &self.device) {
            self.device = Some(manager.get_data_device(seat, qh, ()));
        }
    }

    /// Off forgets the entries and reads nothing any more.
    fn switch(&mut self, on: bool) {
        self.on = on;
        self.current = None;
        if on {
            self.read();
        } else {
            self.serial += 1;
            self.history.clear();
            self.withdraw();
        }
    }

    /// Takes back what the shell itself offers (an entry chosen from the
    /// history, or one whose program has ended). What another program
    /// offers is that program's.
    fn withdraw(&self) {
        let own = self.offer_types().iter().any(|t| t == clipboard::OWN);
        if let (true, Some(device)) = (own, &self.device) {
            device.set_selection(None);
        }
    }

    /// Another selection, or none.
    fn selected(&mut self, next: Option<ExtDataControlOfferV1>, qh: &QueueHandle<NiwoeShell>) {
        if let Some(old) = std::mem::replace(&mut self.offer, next) {
            old.destroy();
        }
        self.empty = self.offer.is_none();
        if self.empty {
            // A read still running decides when it is done (`collect`).
            if let Some(id) = self.current {
                self.offer_again(id, qh);
            }
            return;
        }
        self.serial += 1;
        let own = self.offer_types().iter().any(|t| t == clipboard::OWN);
        if !own {
            self.current = None;
            self.read();
        }
    }

    fn offer_types(&self) -> Vec<String> {
        let types = self.offer.as_ref().and_then(|o| o.data::<Types>());
        types
            .and_then(|t| t.0.lock().ok().map(|t| t.clone()))
            .unwrap_or_default()
    }

    /// Reads the selection into the history.
    fn read(&self) {
        let Some(offer) = self.offer.as_ref().filter(|_| self.on) else {
            return;
        };
        let mut pipes = Vec::new();
        for mime in clipboard::wanted(&self.offer_types()) {
            let Ok((reader, writer)) = std::io::pipe() else {
                return;
            };
            offer.receive(mime.to_string(), writer.as_fd());
            pipes.push((mime, OwnedFd::from(reader)));
        }
        if pipes.is_empty() {
            return;
        }
        let (serial, results) = (self.serial, self.results.0.clone());
        transfer("clipboard-read", move || {
            let until = Instant::now() + TRANSFER;
            let read = pipes
                .into_iter()
                .filter_map(|(mime, fd)| Some((mime, receive(fd, clipboard::limit(mime), until)?)))
                .collect();
            if let Some(clip) = Clip::new(read) {
                if results.send((serial, clip)).is_ok() {
                    crate::wake::wake();
                }
            }
        });
    }

    /// Takes over what was read; true when the list changed.
    fn collect(&mut self, qh: &QueueHandle<NiwoeShell>) -> bool {
        let mut changed = false;
        while let Ok((serial, clip)) = self.results.1.try_recv() {
            // Read before the history was turned off.
            if !self.on {
                continue;
            }
            let id = self.history.add(clip);
            changed = true;
            if serial == self.serial {
                self.current = Some(id);
                if self.empty {
                    self.offer_again(id, qh);
                }
            }
        }
        changed
    }

    /// Puts an entry into the clipboard, offered by the shell.
    fn offer_again(&mut self, id: u64, qh: &QueueHandle<NiwoeShell>) {
        let (Some(manager), Some(device), Some(clip)) =
            (&self.manager, &self.device, self.history.get(id))
        else {
            return;
        };
        let source = manager.create_data_source(qh, Offered(Arc::clone(&clip.formats)));
        for name in clip.formats.iter().flat_map(|f| &f.names) {
            source.offer((*name).to_string());
        }
        source.offer(clipboard::OWN.to_string());
        device.set_selection(Some(&source));
        self.current = Some(id);
        self.empty = false;
        // A read still running is older than this.
        self.serial += 1;
    }
}

/// Runs a transfer in its own thread, unless too many are running.
fn transfer(name: &str, work: impl FnOnce() + Send + 'static) {
    if TRANSFERS.fetch_add(1, Ordering::Relaxed) >= MAX_TRANSFERS {
        TRANSFERS.fetch_sub(1, Ordering::Relaxed);
        tracing::warn!("{name}: too many transfers at once");
        return;
    }
    let done = move || {
        work();
        TRANSFERS.fetch_sub(1, Ordering::Relaxed);
    };
    if let Err(error) = std::thread::Builder::new().name(name.into()).spawn(done) {
        TRANSFERS.fetch_sub(1, Ordering::Relaxed);
        tracing::warn!("{name}: {error}");
    }
}

/// Waits until `fd` can be read or written; false when the time is up.
fn ready(fd: &impl AsRawFd, events: libc::c_short, until: Instant) -> bool {
    loop {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return false;
        }
        let mut poll = libc::pollfd {
            fd: fd.as_raw_fd(),
            events,
            revents: 0,
        };
        let wait = left.as_millis().clamp(1, 60_000) as libc::c_int;
        // SAFETY: one valid pollfd that lives through the call.
        match unsafe { libc::poll(&raw mut poll, 1, wait) } {
            0 => return false,
            n if n > 0 => return true,
            _ if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted => {}
            _ => return false,
        }
    }
}

/// Everything from a pipe; `None` when it is more than `limit` or too slow.
fn receive(fd: OwnedFd, limit: usize, until: Instant) -> Option<Vec<u8>> {
    let mut file = File::from(fd);
    let mut out = Vec::new();
    let mut chunk = [0u8; 16 * 1024];
    loop {
        if !ready(&file, libc::POLLIN, until) {
            return None;
        }
        match file.read(&mut chunk) {
            Ok(0) => return Some(out),
            Ok(n) if out.len() + n > limit => return None,
            Ok(n) => out.extend_from_slice(&chunk[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return None,
        }
    }
}

/// Writes an entry to the program that pastes it.
fn send(fd: OwnedFd, data: &[u8], until: Instant) {
    // Without this one write of a large entry could block for good.
    // SAFETY: plain flag calls on a descriptor we own.
    unsafe {
        let flags = libc::fcntl(fd.as_raw_fd(), libc::F_GETFL);
        if flags >= 0 {
            libc::fcntl(fd.as_raw_fd(), libc::F_SETFL, flags | libc::O_NONBLOCK);
        }
    }
    let mut file = File::from(fd);
    let mut left = data;
    while !left.is_empty() && ready(&file, libc::POLLOUT, until) {
        match file.write(left) {
            Ok(0) => return,
            Ok(n) => left = &left[n..],
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted
                ) => {}
            Err(_) => return,
        }
    }
}

impl NiwoeShell {
    /// The Hub with the history, or closed again.
    pub(crate) fn toggle_clipboard(&mut self, qh: &QueueHandle<Self>) {
        if self.hub_visible() && self.hub.clipboard {
            self.toggle_launcher();
            return;
        }
        if !self.launcher.state.open {
            self.toggle_launcher();
        } else if !self.hub_visible() {
            self.launcher.window_picker = None;
            self.return_to_hub(qh);
        }
        self.show_clipboard();
    }

    /// The history as the Hub's list.
    pub(crate) fn show_clipboard(&mut self) {
        self.launcher.search_query.clear();
        self.launcher.hub_search_active = false;
        self.launcher.hub_hovered = None;
        self.hub.all_apps = false;
        self.hub.clipboard = true;
        self.hub.selected = Some(0);
        self.launcher.dirty = true;
    }

    pub(crate) fn poll_clipboard(&mut self, qh: &QueueHandle<Self>) {
        let target = self.hub_selection_target();
        if self.clipboard.collect(qh) && self.hub_visible() && self.hub.clipboard {
            self.reconcile_hub_selection(target);
            self.launcher.dirty = true;
            self.draw_launcher(qh, super::RepaintReason::Ipc);
        }
    }

    /// Puts a chosen entry into the clipboard.
    pub(crate) fn choose_clip(&mut self, qh: &QueueHandle<Self>, id: u64) {
        self.clipboard.history.raise(id);
        self.clipboard.offer_again(id, qh);
    }

    /// Forgets one entry, also as the clipboard when the shell offers it.
    pub(crate) fn forget_clip(&mut self, id: u64) {
        self.clipboard.history.remove(id);
        if self.clipboard.current == Some(id) {
            self.clipboard.current = None;
            self.clipboard.withdraw();
        }
    }

    pub(crate) fn clear_clips(&mut self) {
        self.clipboard.history.clear();
        self.clipboard.current = None;
        self.clipboard.withdraw();
        self.hub.selected = Some(0);
    }

    pub(crate) fn switch_clipboard_history(&mut self) {
        let on = !self.clipboard.on;
        self.clipboard.switch(on);
        niwoe_config::NiwoeConfig::save_clipboard_history(on);
        self.hub.selected = Some(0);
    }
}

impl Dispatch<ExtDataControlManagerV1, ()> for NiwoeShell {
    fn event(
        _: &mut Self,
        _: &ExtDataControlManagerV1,
        _: manager::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ExtDataControlDeviceV1, ()> for NiwoeShell {
    fn event(
        state: &mut Self,
        proxy: &ExtDataControlDeviceV1,
        event: device::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match event {
            device::Event::Selection { id } => state.clipboard.selected(id, qh),
            // Marked text (middle click) is no copy: not kept.
            device::Event::PrimarySelection { id: Some(offer) } => offer.destroy(),
            device::Event::Finished => {
                proxy.destroy();
                state.clipboard.device = None;
            }
            _ => {}
        }
    }

    event_created_child!(NiwoeShell, ExtDataControlDeviceV1, [
        device::EVT_DATA_OFFER_OPCODE => (ExtDataControlOfferV1, Types::default()),
    ]);
}

impl Dispatch<ExtDataControlOfferV1, Types> for NiwoeShell {
    fn event(
        _: &mut Self,
        _: &ExtDataControlOfferV1,
        event: offer::Event,
        types: &Types,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let offer::Event::Offer { mime_type } = event {
            if let Ok(mut types) = types.0.lock() {
                if types.len() < MAX_TYPES {
                    types.push(mime_type);
                }
            }
        }
    }
}

impl Dispatch<ExtDataControlSourceV1, Offered> for NiwoeShell {
    fn event(
        _: &mut Self,
        proxy: &ExtDataControlSourceV1,
        event: source::Event,
        offered: &Offered,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            source::Event::Send { mime_type, fd } => {
                let formats = Arc::clone(&offered.0);
                transfer("clipboard-send", move || {
                    let format = formats.iter().find(|f| f.names.contains(&&*mime_type));
                    if let Some(format) = format {
                        send(fd, &format.data, Instant::now() + TRANSFER);
                    }
                });
            }
            source::Event::Cancelled => proxy.destroy(),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pipe() -> (OwnedFd, OwnedFd) {
        let (r, w) = std::io::pipe().unwrap();
        (r.into(), w.into())
    }

    fn soon(ms: u64) -> Instant {
        Instant::now() + Duration::from_millis(ms)
    }

    #[test]
    fn a_large_entry_goes_through_whole() {
        let data: Vec<u8> = (0..500_000u32).map(|i| i as u8).collect();
        let (r, w) = pipe();
        let sent = data.clone();
        let writer = std::thread::spawn(move || send(w, &sent, soon(5000)));
        assert_eq!(receive(r, 1 << 20, soon(5000)), Some(data));
        writer.join().unwrap();
    }

    #[test]
    fn too_much_and_too_slow_are_given_up() {
        let (r, w) = pipe();
        let writer = std::thread::spawn(move || send(w, &[b'x'; 5000], soon(1000)));
        assert_eq!(receive(r, 4000, soon(1000)), None);
        writer.join().unwrap();
        // Nobody writes, nobody closes.
        let (r, _w) = pipe();
        assert_eq!(receive(r, 4000, soon(50)), None);
        // Nobody reads: the pipe fills up, the writer gives up in time.
        let (_r, w) = pipe();
        let start = Instant::now();
        send(w, &vec![0; 1 << 20], soon(100));
        assert!(start.elapsed() < Duration::from_secs(2));
    }
}
