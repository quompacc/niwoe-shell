//! The clipboard, for text. Reading and writing go through pipes in short
//! threads: a program that hangs never stops the window.

use niwoe_client::clip::{copy_text, receive_text, TEXTS};

use super::{Got, Ui};

const MAX_BYTES: usize = 32 << 20;

impl Ui {
    pub(super) fn ask_clipboard(&self) {
        let got = self.got.clone();
        receive_text(self.wl.offer.as_ref(), &TEXTS, MAX_BYTES, move |bytes| {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            let _ = got.send(Got::Pasted(text));
        });
        self.wl.flush();
    }

    pub(super) fn copy(&self, text: String) {
        copy_text(&self.wl, self.serial, &text);
    }
}

niwoe_client::pastes!(Ui);
niwoe_client::copies!(Ui);
