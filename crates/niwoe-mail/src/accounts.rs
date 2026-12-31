//! The accounts (`~/.config/niwoe/mail.toml`): where they are and what they
//! are called. Their passwords are in the keyring ([`crate::secret`]).

use std::io::Result;
use std::path::PathBuf;

use niwoe_sys::atomic_file::{write_atomic, MODE_PRIVATE};
use serde::{Deserialize, Serialize};

use crate::cal::{Kind, View};
use crate::server::Server;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    /// Its name in the keyring; never given to another one.
    pub id: u32,
    pub address: String,
    /// What others see beside the address.
    #[serde(default = "own_name")]
    pub name: String,
    /// What the provider calls itself.
    pub provider: String,
    /// Where its calendars are, once the user wants them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calendar: Option<String>,
    /// And its address books.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contacts: Option<String>,
    pub imap: Server,
    pub smtp: Server,
}

impl Account {
    pub fn place(&self, kind: Kind) -> &Option<String> {
        match kind {
            Kind::Dates => &self.calendar,
            Kind::People => &self.contacts,
        }
    }

    pub fn set_place(&mut self, kind: Kind, at: Option<String>) {
        match kind {
            Kind::Dates => self.calendar = at,
            Kind::People => self.contacts = at,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Accounts {
    /// The number the next account gets.
    next: u32,
    /// How the calendar showed last.
    pub view: View,
    #[serde(rename = "account")]
    pub all: Vec<Account>,
}

/// The user's full name; empty if the system does not know it.
pub fn own_name() -> String {
    let account = niwoe_sys::account::Account::own();
    let name = account.and_then(|a| niwoe_sys::account::full_name(&a.gecos));
    name.unwrap_or_default()
}

fn file() -> PathBuf {
    niwoe_config::config_directory().join("mail.toml")
}

impl Accounts {
    /// `Err` when there is a file that cannot be read: writing over it
    /// would lose the accounts in it.
    pub fn load() -> std::result::Result<Accounts, String> {
        match std::fs::read_to_string(file()) {
            Ok(text) => toml::from_str(&text).map_err(|e| e.to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Accounts::default()),
            Err(e) => Err(e.to_string()),
        }
    }

    pub fn save(&self) -> Result<()> {
        let text = toml::to_string(self).map_err(std::io::Error::other)?;
        write_atomic(&file(), text.as_bytes(), MODE_PRIVATE)
    }

    pub fn next_id(&self) -> u32 {
        let used = self.all.iter().map(|a| a.id + 1).max();
        self.next.max(used.unwrap_or(0))
    }

    pub fn add(&mut self, account: Account) {
        self.next = account.id + 1;
        self.all.push(account);
    }

    pub fn has(&self, address: &str) -> bool {
        let same = |a: &Account| a.address.eq_ignore_ascii_case(address);
        self.all.iter().any(same)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{address::Address, providers::known};

    #[test]
    fn accounts_survive_the_file_and_numbers_are_not_used_twice() {
        let setup = known(&Address::parse("erika@gmx.de").unwrap()).unwrap();
        let account = |id| Account {
            id,
            address: "erika@gmx.de".into(),
            name: "Erika".into(),
            provider: setup.name.clone(),
            imap: setup.imap.clone(),
            smtp: setup.smtp.clone(),
            calendar: Some("https://dav.example.org/".into()),
            contacts: None,
        };
        let mut all = Accounts::default();
        assert_eq!(all.next_id(), 0);
        all.add(account(0));
        all.add(account(all.next_id()));
        let text = toml::to_string(&all).unwrap();
        let read: Accounts = toml::from_str(&text).unwrap();
        assert_eq!(read, all);
        assert!(read.has("Erika@GMX.de") && !read.has("max@gmx.de"));
        all.all.pop();
        assert_eq!(all.next_id(), 2);
    }
}
