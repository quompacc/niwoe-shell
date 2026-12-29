//! The clipboard. What is copied is marked as a secret, so NIWOE's history
//! and others that know the mark do not keep it, and it is taken back
//! after a while. Reading and writing go through pipes in short threads: a
//! program that hangs never stops the window.

use std::os::fd::AsFd;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use niwoe_sys::pipe;
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::calloop::RegistrationToken;
use wayland_client::protocol::{
    wl_data_device::{self, WlDataDevice},
    wl_data_offer::{self, WlDataOffer},
    wl_data_source::{self, WlDataSource},
};
use wayland_client::{event_created_child, Connection, Dispatch, Proxy, QueueHandle};
use zeroize::Zeroizing;

use super::{in_thread, Got, Ui};

/// What was copied can be pasted for so long.
pub const KEPT: Duration = Duration::from_secs(20);
/// The longest a program may take to hand over or take the text.
const TRANSFER: Duration = Duration::from_secs(5);
const MAX_BYTES: usize = 4096;
/// Types of one offer that are looked at.
const MAX_TYPES: usize = 128;
/// Best first.
const TEXTS: [&str; 4] = [
    "text/plain;charset=utf-8",
    "UTF8_STRING",
    "text/plain",
    "STRING",
];
/// Clipboard histories do not keep what has this type with "secret" in it
/// (KeePassXC, KDE; NIWOE's in `niwoe-shell`).
const HINT: &str = "x-kde-passwordManagerHint";

/// The types of an offer, filled before it becomes the selection.
#[derive(Default)]
pub struct Types(Mutex<Vec<String>>);

/// What a source hands out, until it is taken back.
pub type Secret = Arc<Mutex<Option<Zeroizing<String>>>>;

#[derive(Default)]
pub struct Clipboard {
    pub device: Option<WlDataDevice>,
    offer: Option<WlDataOffer>,
    own: Option<(WlDataSource, Secret)>,
    ends: Option<RegistrationToken>,
}

fn empty(secret: &Secret) {
    let mut held = secret.lock().unwrap_or_else(|e| e.into_inner());
    *held = None;
}

impl Ui {
    pub(super) fn ask_clipboard(&self) {
        let Some(offer) = &self.clipboard.offer else {
            return;
        };
        let offered = offer.data::<Types>().and_then(|t| t.0.lock().ok());
        let mime = offered.and_then(|t| TEXTS.into_iter().find(|m| t.iter().any(|o| o == m)));
        let (Some(mime), Ok((reader, writer))) = (mime, std::io::pipe()) else {
            return;
        };
        offer.receive(mime.to_owned(), writer.as_fd());
        drop(writer);
        self.wl.flush();
        let got = self.got.clone();
        in_thread("paste", move || {
            let read = pipe::receive(reader.into(), MAX_BYTES, Instant::now() + TRANSFER);
            let bytes = Zeroizing::new(read.unwrap_or_default());
            if let Ok(text) = std::str::from_utf8(&bytes) {
                let _ = got.send(Got::Pasted(Zeroizing::new(text.to_owned())));
            }
        });
    }

    pub(super) fn copy(&mut self, text: Zeroizing<String>) {
        self.take_back();
        let (Some(data), Some(device)) = (&self.wl.data, &self.clipboard.device) else {
            return;
        };
        let secret: Secret = Arc::new(Mutex::new(Some(text)));
        let source = data.create_data_source(&self.wl.qh, Arc::clone(&secret));
        for mime in TEXTS.into_iter().chain([HINT]) {
            source.offer(mime.to_owned());
        }
        device.set_selection(Some(&source), self.serial);
        self.wl.flush();
        self.clipboard.own = Some((source, secret));
        let timer = Timer::from_duration(KEPT);
        let ends = self.handle.insert_source(timer, |_, _, ui| {
            ui.clipboard.ends = None;
            ui.take_back();
            TimeoutAction::Drop
        });
        self.clipboard.ends = ends.ok();
    }

    /// Empty the clipboard, if what is in it is ours. The compositor may
    /// refuse that while another window has the keyboard; then it finds
    /// nothing here any more.
    pub(super) fn take_back(&mut self) {
        if let Some(ends) = self.clipboard.ends.take() {
            self.handle.remove(ends);
        }
        if let Some((source, secret)) = self.clipboard.own.take() {
            empty(&secret);
            if let Some(device) = &self.clipboard.device {
                device.set_selection(None, self.serial);
            }
            source.destroy();
            self.wl.flush();
        }
    }
}

impl Dispatch<WlDataDevice, ()> for Ui {
    fn event(
        state: &mut Self,
        _: &WlDataDevice,
        event: wl_data_device::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_data_device::Event::Selection { id } => {
                if let Some(old) = std::mem::replace(&mut state.clipboard.offer, id) {
                    old.destroy();
                }
            }
            // Something dragged over the window: not taken.
            wl_data_device::Event::Enter { id: Some(drag), .. } => drag.destroy(),
            _ => {}
        }
    }

    event_created_child!(Ui, WlDataDevice, [
        wl_data_device::EVT_DATA_OFFER_OPCODE => (WlDataOffer, Types::default()),
    ]);
}

impl Dispatch<WlDataOffer, Types> for Ui {
    fn event(
        _: &mut Self,
        _: &WlDataOffer,
        event: wl_data_offer::Event,
        types: &Types,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let (wl_data_offer::Event::Offer { mime_type }, Ok(mut types)) = (event, types.0.lock())
        {
            if types.len() < MAX_TYPES {
                types.push(mime_type);
            }
        }
    }
}

impl Dispatch<WlDataSource, Secret> for Ui {
    fn event(
        state: &mut Self,
        source: &WlDataSource,
        event: wl_data_source::Event,
        secret: &Secret,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_data_source::Event::Send { mime_type, fd } => {
                let held = secret.lock().unwrap_or_else(|e| e.into_inner());
                let text = match mime_type == HINT {
                    true => Some(Zeroizing::new("secret".to_owned())),
                    false => held.clone(),
                };
                drop(held);
                in_thread("copy", move || {
                    let text = text.unwrap_or_default();
                    pipe::send(fd, text.as_bytes(), Instant::now() + TRANSFER);
                });
            }
            wl_data_source::Event::Cancelled => {
                // Something else is in the clipboard now.
                empty(secret);
                let ours = |own: &mut (WlDataSource, Secret)| own.0 == *source;
                if state.clipboard.own.take_if(ours).is_some() {
                    if let Some(ends) = state.clipboard.ends.take() {
                        state.handle.remove(ends);
                    }
                }
                source.destroy();
            }
            _ => {}
        }
    }
}
