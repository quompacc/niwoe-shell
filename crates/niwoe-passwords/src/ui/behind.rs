//! Passwords without its window: the database stays open until it locks by
//! itself, and the bar calls the window back.

use std::path::PathBuf;

use niwoe_client::background::{About, Asked, Entry};
use niwoe_client::look::Look;
use niwoe_i18n::t;

use super::app::State;
use super::{Got, Ui, APP_ID};
use crate::settings::Settings;

const OPEN: &str = "open";
const LOCK: &str = "lock";
const AFTER: &str = "after";
const QUIT: &str = "quit";

pub fn about() -> About {
    About {
        id: APP_ID,
        title: t!("Passwords"),
    }
}

pub fn entries(settings: &Settings) -> Vec<Entry> {
    let minutes = settings.lock_after.minutes();
    let after = match minutes {
        1 => t!("Locks after 1 minute").to_owned(),
        _ => t!("Locks after {minutes} minutes", minutes = minutes),
    };
    vec![
        Entry::new(OPEN, t!("Open")),
        Entry::new(LOCK, t!("Lock")),
        Entry::new(AFTER, &after),
        Entry::new(QUIT, t!("Quit")),
    ]
}

impl Ui {
    /// Closing puts the window away: something is open behind it.
    pub(super) fn stays(&self) -> bool {
        let open = matches!(self.app.state, State::Open(_));
        self.behind.is_some() && (open || self.app.reopen.sealed.is_some())
    }

    pub(super) fn put_away(&mut self) {
        self.app.no_touch();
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
                self.ask_touch();
            }
            Asked::Menu(OPEN) | Asked::Message(_) => {
                self.window.show(&self.wl, &Look::load(), None);
                self.alive();
                self.ask_touch();
            }
            Asked::Menu(LOCK) => self.lock(),
            Asked::Menu(AFTER) => {
                self.app.settings.lock_after = self.app.settings.lock_after.next();
                self.app.settings.save();
                if let Some(behind) = &self.behind {
                    behind.entries(entries(&self.app.settings));
                }
                self.alive();
            }
            Asked::Menu(_) => self.quit(),
        }
    }
}
