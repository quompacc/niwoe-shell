//! The clipboard, for text. Reading and writing go through pipes in short
//! threads: a program that hangs never stops the window.

use std::os::fd::AsFd;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use niwoe_sys::pipe;
use wayland_client::protocol::{
    wl_data_device::{self, WlDataDevice},
    wl_data_offer::{self, WlDataOffer},
    wl_data_source::{self, WlDataSource},
};
use wayland_client::{event_created_child, Connection, Dispatch, Proxy, QueueHandle};

use super::{in_thread, Got, Ui};

/// The longest a program may take to hand over or take something.
const TRANSFER: Duration = Duration::from_secs(5);
const MAX_BYTES: usize = 32 << 20;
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

/// What a source hands out.
type Wares = Arc<Vec<u8>>;

#[derive(Default)]
pub struct Clipboard {
    pub device: Option<WlDataDevice>,
    offer: Option<WlDataOffer>,
}

fn has(offer: &WlDataOffer, mime: &str) -> bool {
    let offered = offer.data::<Types>().and_then(|t| t.0.lock().ok());
    offered.is_some_and(|t| t.iter().any(|o| o == mime))
}

/// Read `mime` of an offer on a thread and hand it to `then`.
fn receive(offer: &WlDataOffer, mime: &str, then: impl FnOnce(Vec<u8>) + Send + 'static) {
    let Ok((reader, writer)) = std::io::pipe() else {
        return;
    };
    offer.receive(mime.to_owned(), writer.as_fd());
    drop(writer);
    in_thread("paste", move || {
        let read = pipe::receive(reader.into(), MAX_BYTES, Instant::now() + TRANSFER);
        then(read.unwrap_or_default());
    });
}

impl Ui {
    pub(super) fn ask_clipboard(&self) {
        let Some(offer) = &self.clipboard.offer else {
            return;
        };
        let Some(mime) = TEXTS.into_iter().find(|m| has(offer, m)) else {
            return;
        };
        let got = self.got.clone();
        receive(offer, mime, move |bytes| {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            let _ = got.send(Got::Pasted(text));
        });
        self.wl.flush();
    }

    pub(super) fn copy(&mut self, text: String) {
        let (Some(data), Some(device)) = (&self.wl.data, &self.clipboard.device) else {
            return;
        };
        let source = data.create_data_source(&self.wl.qh, Arc::new(text.into_bytes()));
        for mime in TEXTS {
            source.offer(mime.to_owned());
        }
        device.set_selection(Some(&source), self.serial);
        self.wl.flush();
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
        if let wl_data_device::Event::Selection { id } = event {
            if let Some(old) = std::mem::replace(&mut state.clipboard.offer, id) {
                old.destroy();
            }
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
        if let wl_data_offer::Event::Offer { mime_type } = event {
            if let Ok(mut types) = types.0.lock() {
                if types.len() < MAX_TYPES {
                    types.push(mime_type);
                }
            }
        }
    }
}

impl Dispatch<WlDataSource, Wares> for Ui {
    fn event(
        _: &mut Self,
        source: &WlDataSource,
        event: wl_data_source::Event,
        wares: &Wares,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_data_source::Event::Send { fd, .. } => {
                let text = Arc::clone(wares);
                in_thread("copy", move || {
                    pipe::send(fd, &text, Instant::now() + TRANSFER);
                });
            }
            wl_data_source::Event::Cancelled => source.destroy(),
            _ => {}
        }
    }
}
