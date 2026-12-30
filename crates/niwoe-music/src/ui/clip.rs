//! The clipboard of the text fields. Reading and writing go through pipes
//! in short threads: a program that hangs never stops the window.

use niwoe_client::clip::{copy_text, receive_text, TEXTS};
use smithay_client_toolkit::reexports::calloop::channel::Sender;

use super::Ui;

const MAX_BYTES: usize = 64 * 1024;

pub struct Clipboard {
    /// Of the last key: the compositor asks for it when something is copied.
    pub serial: u32,
    pub texts: Sender<String>,
}

impl Clipboard {
    pub fn new(texts: Sender<String>) -> Clipboard {
        Clipboard { serial: 0, texts }
    }
}

impl Ui {
    pub(super) fn ask_clipboard(&self) {
        let texts = self.clipboard.texts.clone();
        receive_text(self.wl.offer.as_ref(), &TEXTS, MAX_BYTES, move |bytes| {
            if let Ok(text) = String::from_utf8(bytes) {
                let _ = texts.send(text);
            }
        });
        self.wl.flush();
    }

    pub(super) fn copy(&self, text: String) {
        copy_text(&self.wl, self.clipboard.serial, &text);
    }
}

niwoe_client::pastes!(Ui);
niwoe_client::copies!(Ui);
