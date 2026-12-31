//! Passwords without its window: the database stays open until it locks by
//! itself, and the bar calls the window back.

use std::path::PathBuf;

use niwoe_client::background::{About, Asked, Entry};
use niwoe_client::look::Look;
use niwoe_i18n::t;

use super::app::State;
use super::{Got, Ui, APP_ID};

const OPEN: &str = "open";
const LOCK: &str = "lock";
const QUIT: &str = "quit";

pub fn about() -> About {
    About {
        id: APP_ID,
        title: t!("Passwords"),
    }
}

pub fn entries() -> Vec<Entry> {
    vec![
        Entry::new(OPEN, t!("Open")),
        Entry::new(LOCK, t!("Lock")),
        Entry::new(QUIT, t!("Quit")),
    ]
}

impl Ui {
    /// Closing puts the window away: something is open behind it.
    pub(super) fn stays(&self) -> bool {
        self.behind.is_some() && matches!(self.app.state, State::Open(_))
    }

    pub(super) fn put_away(&mut self) {
        self.window.put_away();
        self.scratch.forget();
        self.wl.flush();
        niwoe_sys::heap::trim();
    }

    pub(super) fn asked(&mut self, asked: Asked) {
        match asked {
            Asked::Show(words, token) => {
                self.window.show(&self.wl, &Look::load(), token);
                self.alive();
                let other = words.first().map(PathBuf::from);
                if let Some(other) =
                    other.filter(|o| self.app.settings.database.as_ref() != Some(o))
                {
                    // What was typed is kept before the other one opens.
                    self.lock();
                    self.got(Got::Database(Some(other)));
                }
            }
            Asked::Menu(OPEN) | Asked::Message(_) => {
                self.window.show(&self.wl, &Look::load(), None);
                self.alive();
            }
            Asked::Menu(LOCK) => self.lock(),
            Asked::Menu(_) => self.quit(),
        }
    }
}
