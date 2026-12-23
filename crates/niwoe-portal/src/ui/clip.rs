//! The clipboard in the dialog: Ctrl+C, Ctrl+X and Ctrl+V in its text
//! fields. Outside of them Ctrl+C copies the chosen files, and a pasted
//! place opens the place field.
//!
//! Reading and writing go through pipes in short threads: a program that
//! hangs never stops the dialog.

use std::os::fd::AsFd;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use niwoe_sys::pipe;
use smithay_client_toolkit::reexports::calloop::channel::{channel, Event, Sender};
use wayland_client::protocol::{
    wl_data_device::{self, WlDataDevice},
    wl_data_offer::{self, WlDataOffer},
    wl_data_source::{self, WlDataSource},
};
use wayland_client::{event_created_child, Connection, Dispatch, Proxy, QueueHandle};

use super::dialog::{Action, Dialog, Purpose};
use super::dialog_keys::{Key, Mods};
use super::field::Field;
use super::Ui;
use crate::activity::{Activity, Held};
use crate::files::browser::Outcome;
use crate::files::uri;

/// The longest a program may take to hand over or take the text.
const TRANSFER: Duration = Duration::from_secs(5);
/// More than any path; a longer text is not for these fields.
const MAX_BYTES: usize = 64 * 1024;
/// Types of one offer that are looked at.
const MAX_TYPES: usize = 128;
const URIS: &str = "text/uri-list";
/// Best first. Files copied elsewhere may come as addresses only.
const TEXTS: [&str; 5] = [
    "text/plain;charset=utf-8",
    "UTF8_STRING",
    "text/plain",
    "STRING",
    URIS,
];

/// What Ctrl+C puts into the clipboard.
#[derive(Debug, Clone, PartialEq)]
pub struct Copied {
    pub text: String,
    /// The same as addresses, when files were copied.
    pub uris: String,
}

/// The first line of what was pasted, a file's address as its path.
fn line_of(text: &str) -> String {
    let line = text
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('#'))
        .unwrap_or_default();
    match uri::to_path(line) {
        Some(path) => path.to_string_lossy().into_owned(),
        None => line.chars().filter(|c| !c.is_control()).collect(),
    }
}

impl Dialog {
    /// Where the typed place starts in the path bar.
    pub fn location_text_x(&self) -> f32 {
        let d = niwoe_tokens::FileDialog::DEFAULT;
        self.layout.path.x + (d.crumb_pad + d.row_pad) as f32
    }

    /// The field that has the keyboard.
    fn typing(&mut self) -> Option<&mut Field> {
        if self.location.is_some() {
            return self.location.as_mut();
        }
        if self.new_folder.is_some() {
            return self.new_folder.as_mut();
        }
        if let Some(search) = self.search.as_mut().filter(|s| s.focus) {
            return Some(&mut search.field);
        }
        (self.purpose == Purpose::Save && self.name_focus).then_some(&mut self.name)
    }

    /// After the text of `typing` changed.
    fn typed(&mut self) -> Action {
        if self.location.is_some() {
            return Action::Redraw;
        }
        if self.new_folder.is_some() {
            self.new_folder_error = None;
            return Action::Redraw;
        }
        if self.search.as_ref().is_some_and(|s| s.focus) {
            return self.run_search();
        }
        self.name_edited();
        Action::Redraw
    }

    pub(super) fn clip_key(&mut self, key: Key, mods: Mods) -> Option<Action> {
        if !mods.ctrl || mods.alt {
            return None;
        }
        match key {
            Key::Char('v') => Some(Action::Paste),
            Key::Char('c') => Some(match self.typing() {
                Some(field) => copied_text(field.selected()),
                None => self.copy_chosen(),
            }),
            Key::Char('x') => {
                let field = self.typing()?;
                let mut copy = copied_text(field.selected());
                if let Action::Copy(_, then) = &mut copy {
                    field.insert("");
                    **then = self.typed();
                }
                Some(copy)
            }
            _ => None,
        }
    }

    fn copy_chosen(&self) -> Action {
        let paths = match self.browser.accept() {
            Outcome::Choose(paths) => paths,
            Outcome::Enter(dir) => vec![dir],
            Outcome::Nothing => return Action::None,
        };
        let text: Vec<_> = paths.iter().map(|p| p.to_string_lossy()).collect();
        let uris: String = paths.iter().map(|p| uri::from_path(p) + "\r\n").collect();
        Action::Copy(
            Copied {
                text: text.join("\n"),
                uris,
            },
            Box::new(Action::None),
        )
    }

    /// The clipboard's text, asked for with `Action::Paste`.
    pub fn paste(&mut self, text: &str) -> Action {
        let line = line_of(text);
        if line.is_empty() || self.chooser.is_some() || self.confirm.is_some() {
            return Action::None;
        }
        if let Some(field) = self.typing() {
            field.insert(&line);
            return self.typed();
        }
        if line.starts_with(['/', '~']) {
            self.location = Some(Field::new(&line));
            return Action::Redraw;
        }
        self.start_search(&line)
    }
}

fn copied_text(text: &str) -> Action {
    if text.is_empty() {
        return Action::None;
    }
    Action::Copy(
        Copied {
            text: text.to_owned(),
            uris: String::new(),
        },
        Box::new(Action::None),
    )
}

/// The types of an offer, filled before it becomes the selection.
#[derive(Default)]
pub struct Types(Mutex<Vec<String>>);

pub struct Clipboard {
    activity: Arc<Activity>,
    /// What we offer; the portal stays until something else is copied.
    own: Option<(WlDataSource, Held)>,
    device: Option<WlDataDevice>,
    offer: Option<WlDataOffer>,
    /// Of the last key: the compositor asks for it when something is copied.
    pub serial: u32,
    texts: Option<Sender<(u32, String)>>,
}

impl Clipboard {
    pub fn new(activity: Arc<Activity>) -> Self {
        Self {
            activity,
            own: None,
            device: None,
            offer: None,
            serial: 0,
            texts: None,
        }
    }
}

impl Ui {
    pub(super) fn listen_clipboard(&mut self) {
        let Some(wl) = self.wl.as_ref() else { return };
        if let (Some(data), Some(seat)) = (&wl.data, &wl.seat) {
            self.clipboard.device = Some(data.get_data_device(seat, &wl.qh, ()));
        }
        if self.clipboard.texts.is_none() {
            let (tx, rx) = channel::<(u32, String)>();
            let source = self.handle.insert_source(rx, |event, _, ui| {
                if let Event::Msg((id, text)) = event {
                    ui.pasted(id, &text);
                }
            });
            match source {
                Ok(_) => self.clipboard.texts = Some(tx),
                Err(e) => tracing::warn!("clipboard channel: {e}"),
            }
        }
    }

    /// Reads the clipboard's text for window `id`.
    pub(super) fn ask_clipboard(&self, id: u32) {
        let (Some(offer), Some(texts)) = (&self.clipboard.offer, &self.clipboard.texts) else {
            return;
        };
        let offered = offer.data::<Types>().and_then(|t| t.0.lock().ok());
        let mime = offered.and_then(|t| TEXTS.into_iter().find(|m| t.iter().any(|o| o == m)));
        let (Some(mime), Ok((reader, writer))) = (mime, std::io::pipe()) else {
            return;
        };
        offer.receive(mime.to_owned(), writer.as_fd());
        drop(writer);
        if let Some(wl) = self.wl.as_ref() {
            wl.flush();
        }
        let texts = texts.clone();
        in_thread("paste", move || {
            let read = pipe::receive(reader.into(), MAX_BYTES, Instant::now() + TRANSFER);
            if let Some(text) = read.and_then(|bytes| String::from_utf8(bytes).ok()) {
                let _ = texts.send((id, text));
            }
        });
    }

    fn pasted(&mut self, id: u32, text: &str) {
        let mut action = Action::None;
        self.with_window(Some(id), |w, _, _| {
            if w.accepts_input() {
                action = w.dialog.paste(text);
            }
        });
        self.apply(id, action, None);
    }

    pub(super) fn copy(&mut self, copied: Copied) {
        let (Some(wl), Some(device)) = (&self.wl, &self.clipboard.device) else {
            return;
        };
        let Some(data) = &wl.data else { return };
        let files = !copied.uris.is_empty();
        let source = data.create_data_source(&wl.qh, Arc::new(copied));
        for mime in TEXTS.into_iter().filter(|m| files || *m != URIS) {
            source.offer(mime.to_owned());
        }
        device.set_selection(Some(&source), self.clipboard.serial);
        wl.flush();
        self.clipboard.own = Some((source, self.clipboard.activity.hold()));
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
            // Something dragged over the dialog: not taken.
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

impl Dispatch<WlDataSource, Arc<Copied>> for Ui {
    fn event(
        state: &mut Self,
        source: &WlDataSource,
        event: wl_data_source::Event,
        copied: &Arc<Copied>,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_data_source::Event::Send { mime_type, fd } => {
                let copied = Arc::clone(copied);
                in_thread("copy", move || {
                    let text = if mime_type == URIS {
                        &copied.uris
                    } else {
                        &copied.text
                    };
                    pipe::send(fd, text.as_bytes(), Instant::now() + TRANSFER);
                });
            }
            wl_data_source::Event::Cancelled => {
                let own = &mut state.clipboard.own;
                if own.as_ref().is_some_and(|(ours, _)| ours == source) {
                    *own = None;
                }
                source.destroy();
            }
            _ => {}
        }
    }
}
