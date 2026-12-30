//! The clipboard of a window. Reading and writing go through pipes in short
//! threads: a program that hangs never stops the window.

use std::os::fd::{AsFd, OwnedFd};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use niwoe_sys::pipe;
use wayland_client::protocol::{
    wl_data_device::{self, WlDataDevice},
    wl_data_offer::{self, WlDataOffer},
    wl_data_source::{self, WlDataSource},
};
use wayland_client::{event_created_child, Connection, Dispatch, Proxy, QueueHandle};

use crate::program::Program;
use crate::start::in_thread;
use crate::wl::Wl;

/// The longest a program may take to hand over or take something.
const TRANSFER: Duration = Duration::from_secs(5);
/// Types of one offer that are looked at.
const MAX_TYPES: usize = 128;
/// Text, best first.
pub const TEXTS: [&str; 4] = [
    "text/plain;charset=utf-8",
    "UTF8_STRING",
    "text/plain",
    "STRING",
];
pub const URIS: &str = "text/uri-list";

/// The types of an offer, filled before it becomes the selection.
#[derive(Default)]
pub struct Types(Mutex<Vec<String>>);

impl Types {
    pub fn add(&self, mime: String) {
        if let Ok(mut types) = self.0.lock() {
            if types.len() < MAX_TYPES {
                types.push(mime);
            }
        }
    }
}

pub fn has(offer: &WlDataOffer, mime: &str) -> bool {
    let offered = offer.data::<Types>().and_then(|t| t.0.lock().ok());
    offered.is_some_and(|t| t.iter().any(|o| o == mime))
}

/// Read `mime` of an offer, at most `max` bytes, on a thread and hand it to
/// `then`; nothing when it did not come. The connection is to be flushed.
pub fn receive(
    offer: &WlDataOffer,
    mime: &str,
    max: usize,
    then: impl FnOnce(Vec<u8>) + Send + 'static,
) {
    let Ok((reader, writer)) = std::io::pipe() else {
        return;
    };
    offer.receive(mime.to_owned(), writer.as_fd());
    drop(writer);
    in_thread("paste", move || {
        let read = pipe::receive(reader.into(), max, Instant::now() + TRANSFER);
        then(read.unwrap_or_default());
    });
}

/// As [`receive`], the best of `texts` there is; `then` is not asked when
/// nothing came, for an empty text would replace what is selected.
pub fn receive_text(
    offer: Option<&WlDataOffer>,
    texts: &[&str],
    max: usize,
    then: impl FnOnce(Vec<u8>) + Send + 'static,
) {
    let Some(offer) = offer else { return };
    if let Some(mime) = texts.iter().find(|m| has(offer, m)) {
        receive(offer, mime, max, |bytes| {
            if !bytes.is_empty() {
                then(bytes);
            }
        });
    }
}

/// Hand `bytes` to the program that pastes.
pub fn hand(fd: OwnedFd, bytes: impl AsRef<[u8]> + Send + 'static) {
    in_thread("copy", move || {
        pipe::send(fd, bytes.as_ref(), Instant::now() + TRANSFER);
    });
}

/// Text a window copied; it is handed out until something else is.
pub type Copied = Arc<str>;

/// Put `text` into the clipboard. `serial`: of the last key or press.
pub fn copy_text<U: Dispatch<WlDataSource, Copied> + 'static>(wl: &Wl<U>, serial: u32, text: &str) {
    let (Some(data), Some(device)) = (&wl.data, &wl.clipboard) else {
        return;
    };
    let source = data.create_data_source(&wl.qh, Copied::from(text));
    for mime in TEXTS {
        source.offer(mime.to_owned());
    }
    device.set_selection(Some(&source), serial);
    wl.flush();
}

/// Let a window use [`copy_text`].
#[macro_export]
macro_rules! copies {
    ($ui:ty) => {
        wayland_client::delegate_dispatch!($ui: [
            wayland_client::protocol::wl_data_source::WlDataSource: $crate::clip::Copied
        ] => $crate::clip::Events);
    };
}

impl<U: Dispatch<WlDataSource, Copied>> Dispatch<WlDataSource, Copied, U> for Events {
    fn event(
        _: &mut U,
        source: &WlDataSource,
        event: wl_data_source::Event,
        text: &Copied,
        _: &Connection,
        _: &QueueHandle<U>,
    ) {
        match event {
            wl_data_source::Event::Send { fd, .. } => hand(fd, text.to_string()),
            wl_data_source::Event::Cancelled => source.destroy(),
            _ => {}
        }
    }
}

/// A program that pastes, and takes nothing that is dragged over it.
pub trait Pastes: Dispatch<WlDataDevice, ()> + Dispatch<WlDataOffer, Types> + 'static {
    /// What is in the clipboard.
    fn offer(&mut self) -> &mut Option<WlDataOffer>;
}

impl<U> Pastes for U
where
    U: Program + Dispatch<WlDataDevice, ()> + Dispatch<WlDataOffer, Types>,
{
    fn offer(&mut self) -> &mut Option<WlDataOffer> {
        &mut self.parts().wl.offer
    }
}

/// Connect a [`Pastes`] to the clipboard.
#[macro_export]
macro_rules! pastes {
    ($ui:ty) => {
        wayland_client::delegate_dispatch!($ui: [
            wayland_client::protocol::wl_data_device::WlDataDevice: ()
        ] => $crate::clip::Events);
        wayland_client::delegate_dispatch!($ui: [
            wayland_client::protocol::wl_data_offer::WlDataOffer: $crate::clip::Types
        ] => $crate::clip::Events);
    };
}

pub struct Events;

impl<U: Pastes> Dispatch<WlDataDevice, (), U> for Events {
    fn event(
        ui: &mut U,
        _: &WlDataDevice,
        event: wl_data_device::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<U>,
    ) {
        match event {
            wl_data_device::Event::Selection { id } => {
                if let Some(old) = std::mem::replace(ui.offer(), id) {
                    old.destroy();
                }
            }
            wl_data_device::Event::Enter { id: Some(drag), .. } => drag.destroy(),
            _ => {}
        }
    }

    event_created_child!(U, WlDataDevice, [
        wl_data_device::EVT_DATA_OFFER_OPCODE => (WlDataOffer, Types::default()),
    ]);
}

impl<U: Pastes> Dispatch<WlDataOffer, Types, U> for Events {
    fn event(
        _: &mut U,
        _: &WlDataOffer,
        event: wl_data_offer::Event,
        types: &Types,
        _: &Connection,
        _: &QueueHandle<U>,
    ) {
        if let wl_data_offer::Event::Offer { mime_type } = event {
            types.add(mime_type);
        }
    }
}
