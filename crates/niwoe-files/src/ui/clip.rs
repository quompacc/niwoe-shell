//! The clipboard: text of the fields, and files as other file managers
//! read and write them. Reading and writing go through pipes in short
//! threads: a program that hangs never stops the window.

use std::os::fd::AsFd;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use niwoe_folder::uri;
use niwoe_sys::pipe;
use wayland_client::protocol::{
    wl_data_device::{self, WlDataDevice},
    wl_data_offer::{self, WlDataOffer},
    wl_data_source::{self, WlDataSource},
};
use wayland_client::{event_created_child, Connection, Dispatch, Proxy, QueueHandle};

use super::errand::{in_thread, Got};
use super::Ui;

/// The longest a program may take to hand over or take something.
const TRANSFER: Duration = Duration::from_secs(5);
const MAX_BYTES: usize = 8 * 1024 * 1024;
/// Types of one offer that are looked at.
const MAX_TYPES: usize = 128;
/// Best first.
const TEXTS: [&str; 4] = [
    "text/plain;charset=utf-8",
    "UTF8_STRING",
    "text/plain",
    "STRING",
];
pub const URIS: &str = "text/uri-list";
/// "copy" or "cut" in the first line, then the addresses (GNOME, Thunar).
const GNOME: &str = "x-special/gnome-copied-files";
/// "1" for cut (KDE).
const KDE: &str = "application/x-kde-cutselection";

/// The types of an offer, filled before it becomes the selection.
#[derive(Default)]
pub struct Types(Mutex<Vec<String>>);

/// What a source hands out, by type.
pub type Wares = Arc<Vec<(&'static str, Vec<u8>)>>;

/// Files out of a clipboard.
#[derive(Debug, Default, PartialEq)]
pub struct Files {
    pub paths: Vec<PathBuf>,
    pub cut: bool,
}

#[derive(Default)]
pub struct Clipboard {
    pub device: Option<WlDataDevice>,
    offer: Option<WlDataOffer>,
    /// Files of ours that are in it.
    own: Option<WlDataSource>,
    /// Of the last key: the compositor asks for it when something is copied.
    pub serial: u32,
}

pub fn has(offer: &WlDataOffer, mime: &str) -> bool {
    let offered = offer.data::<Types>().and_then(|t| t.0.lock().ok());
    offered.is_some_and(|t| t.iter().any(|o| o == mime))
}

/// Read `mime` of an offer on a thread and hand it to `then`.
pub fn receive(offer: &WlDataOffer, mime: &str, then: impl FnOnce(Vec<u8>) + Send + 'static) {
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

/// The addresses of files as every program reads them.
pub fn uri_list(paths: &[PathBuf]) -> Vec<u8> {
    let mut out = String::new();
    for path in paths {
        out.push_str(&uri::from_path(path));
        out.push_str("\r\n");
    }
    out.into_bytes()
}

/// What a source with these files offers.
pub fn wares(paths: &[PathBuf], cut: bool) -> Wares {
    let list = uri_list(paths);
    let mut gnome = if cut { "cut" } else { "copy" }.to_owned();
    let mut text = String::new();
    for path in paths {
        gnome.push('\n');
        gnome.push_str(&uri::from_path(path));
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(&path.to_string_lossy());
    }
    let mut out = vec![
        (GNOME, gnome.into_bytes()),
        (URIS, list),
        (KDE, if cut { b"1".to_vec() } else { b"0".to_vec() }),
    ];
    out.extend(TEXTS.map(|m| (m, text.clone().into_bytes())));
    Arc::new(out)
}

/// The files named in a clipboard; other addresses are left out.
pub fn files_of(bytes: &[u8]) -> Files {
    let text = String::from_utf8_lossy(bytes);
    let mut lines = text.lines().map(str::trim).peekable();
    let cut = lines.next_if(|l| *l == "cut" || *l == "copy") == Some("cut");
    Files {
        paths: lines
            .filter(|l| !l.starts_with('#'))
            .filter_map(uri::to_path)
            .collect(),
        cut,
    }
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
            if let Ok(text) = String::from_utf8(bytes) {
                let _ = got.send(Got::Text(text));
            }
        });
        self.wl.flush();
    }

    /// The files in the clipboard, to be put into `dir`.
    pub(super) fn ask_files(&self, dir: PathBuf) {
        let Some(offer) = &self.clipboard.offer else {
            return;
        };
        let Some(mime) = [GNOME, URIS].into_iter().find(|m| has(offer, m)) else {
            return;
        };
        let got = self.got.clone();
        receive(offer, mime, move |bytes| {
            let _ = got.send(Got::Files(files_of(&bytes), dir));
        });
        self.wl.flush();
    }

    pub(super) fn copy(&mut self, text: String) {
        let text = text.into_bytes();
        let wares = TEXTS.map(|m| (m, text.clone())).to_vec();
        self.offer(Arc::new(wares));
    }

    pub(super) fn copy_files(&mut self, paths: Vec<PathBuf>, cut: bool) {
        let source = self.offer(wares(&paths, cut));
        self.clipboard.own = source;
        self.app.work.cut = if cut { paths } else { Vec::new() };
    }

    fn offer(&mut self, wares: Wares) -> Option<WlDataSource> {
        let (Some(data), Some(device)) = (&self.wl.data, &self.clipboard.device) else {
            return None;
        };
        let types: Vec<&'static str> = wares.iter().map(|w| w.0).collect();
        let source = data.create_data_source(&self.wl.qh, wares);
        for mime in types {
            source.offer(mime.to_owned());
        }
        device.set_selection(Some(&source), self.serial);
        self.wl.flush();
        Some(source)
    }

    /// What was cut has been moved: the clipboard is empty.
    pub(super) fn forget_cut(&mut self) {
        self.app.work.cut.clear();
        if let (Some(_), Some(device)) = (self.clipboard.own.take(), &self.clipboard.device) {
            device.set_selection(None, self.serial);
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
        use wl_data_device::Event;
        match event {
            Event::Selection { id } => {
                let files = |o: &WlDataOffer| has(o, GNOME) || has(o, URIS);
                state.app.work.paste = id.as_ref().is_some_and(files);
                if let Some(old) = std::mem::replace(&mut state.clipboard.offer, id) {
                    old.destroy();
                }
            }
            Event::Enter {
                serial,
                x,
                y,
                id: Some(offer),
                ..
            } => state.drag_entered(offer, serial, x, y),
            Event::Motion { x, y, .. } => state.drag_moved(x, y),
            Event::Leave => state.drag_left(),
            Event::Drop => state.drag_dropped(),
            _ => {}
        }
    }

    event_created_child!(Ui, WlDataDevice, [
        wl_data_device::EVT_DATA_OFFER_OPCODE => (WlDataOffer, Types::default()),
    ]);
}

impl Dispatch<WlDataOffer, Types> for Ui {
    fn event(
        state: &mut Self,
        _: &WlDataOffer,
        event: wl_data_offer::Event,
        types: &Types,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_data_offer::Event::Offer { mime_type } => {
                if let Ok(mut types) = types.0.lock() {
                    if types.len() < MAX_TYPES {
                        types.push(mime_type);
                    }
                }
            }
            wl_data_offer::Event::SourceActions { source_actions } => {
                state.drag_allows(source_actions);
            }
            _ => {}
        }
    }
}

impl Dispatch<WlDataSource, Wares> for Ui {
    fn event(
        state: &mut Self,
        source: &WlDataSource,
        event: wl_data_source::Event,
        wares: &Wares,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_data_source::Event::Send { mime_type, fd } => {
                let wares = Arc::clone(wares);
                in_thread("copy", move || {
                    if let Some((_, bytes)) = wares.iter().find(|w| w.0 == mime_type) {
                        pipe::send(fd, bytes, Instant::now() + TRANSFER);
                    }
                });
            }
            wl_data_source::Event::Cancelled | wl_data_source::Event::DndFinished => {
                if state.clipboard.own.as_ref() == Some(source) {
                    // Something else is in the clipboard now.
                    state.clipboard.own = None;
                    state.app.work.cut.clear();
                    state.redraw();
                }
                state.carried_away(source);
                source.destroy();
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_survive_the_clipboard_in_both_forms() {
        let paths = vec![PathBuf::from("/a b/ü.txt"), PathBuf::from("/c")];
        for cut in [true, false] {
            let wares = wares(&paths, cut);
            let of = |mime| {
                let ware = wares.iter().find(|w| w.0 == mime).unwrap();
                files_of(&ware.1)
            };
            assert_eq!(of(GNOME).paths, paths);
            assert_eq!(of(GNOME).cut, cut);
            assert_eq!(of(URIS).paths, paths);
        }
        let mixed = b"# Kommentar\r\nhttps://a.b/c\r\nfile:///d\r\n";
        assert_eq!(files_of(mixed).paths, [PathBuf::from("/d")]);
    }
}
