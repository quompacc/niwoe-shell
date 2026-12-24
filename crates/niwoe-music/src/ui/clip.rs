//! The clipboard of the text fields. Reading and writing go through pipes
//! in short threads: a program that hangs never stops the window.

use std::os::fd::AsFd;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use niwoe_sys::pipe;
use smithay_client_toolkit::reexports::calloop::channel::Sender;
use wayland_client::protocol::{
    wl_data_device::{self, WlDataDevice},
    wl_data_offer::{self, WlDataOffer},
    wl_data_source::{self, WlDataSource},
};
use wayland_client::{event_created_child, Connection, Dispatch, Proxy, QueueHandle};

use super::Ui;

/// The longest a program may take to hand over or take the text.
const TRANSFER: Duration = Duration::from_secs(5);
const MAX_BYTES: usize = 64 * 1024;
/// Types of one offer that are looked at.
const MAX_TYPES: usize = 128;
/// Best first.
const TEXTS: [&str; 4] = [
    "text/plain;charset=utf-8",
    "UTF8_STRING",
    "text/plain",
    "STRING",
];

/// The types of an offer, filled before it becomes the selection.
#[derive(Default)]
pub struct Types(Mutex<Vec<String>>);

pub struct Clipboard {
    pub device: Option<WlDataDevice>,
    offer: Option<WlDataOffer>,
    /// Of the last key: the compositor asks for it when something is copied.
    pub serial: u32,
    pub texts: Sender<String>,
}

impl Clipboard {
    pub fn new(texts: Sender<String>) -> Clipboard {
        Clipboard {
            device: None,
            offer: None,
            serial: 0,
            texts,
        }
    }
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
        let texts = self.clipboard.texts.clone();
        in_thread("paste", move || {
            let read = pipe::receive(reader.into(), MAX_BYTES, Instant::now() + TRANSFER);
            if let Some(text) = read.and_then(|bytes| String::from_utf8(bytes).ok()) {
                let _ = texts.send(text);
            }
        });
    }

    pub(super) fn copy(&self, text: String) {
        let (Some(data), Some(device)) = (&self.wl.data, &self.clipboard.device) else {
            return;
        };
        let source = data.create_data_source(&self.wl.qh, Arc::<str>::from(text));
        for mime in TEXTS {
            source.offer(mime.to_owned());
        }
        device.set_selection(Some(&source), self.clipboard.serial);
        self.wl.flush();
    }
}

fn in_thread(name: &str, work: impl FnOnce() + Send + 'static) {
    if let Err(e) = std::thread::Builder::new().name(name.into()).spawn(work) {
        tracing::warn!("{name}: {e}");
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

impl Dispatch<WlDataSource, Arc<str>> for Ui {
    fn event(
        _: &mut Self,
        source: &WlDataSource,
        event: wl_data_source::Event,
        text: &Arc<str>,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_data_source::Event::Send { fd, .. } => {
                let text = Arc::clone(text);
                in_thread("copy", move || {
                    pipe::send(fd, text.as_bytes(), Instant::now() + TRANSFER);
                });
            }
            wl_data_source::Event::Cancelled => source.destroy(),
            _ => {}
        }
    }
}
