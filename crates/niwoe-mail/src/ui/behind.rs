//! Mail without its window: it goes on fetching, says what came, and is
//! called back from the bar, a message or a `mailto:` link.

use niwoe_client::background::{self, About, Asked, Background, Entry};
use niwoe_client::look::Look;
use niwoe_i18n::t;
use niwoe_mail::desk::Line;
use niwoe_mail::letter;
use niwoe_mail::store::ListScope;

use super::app::App;
use super::{Ui, APP_ID};

const OPEN: &str = "open";
const WRITE: &str = "write";
const LOGIN: &str = "login";
const QUIT: &str = "quit";

pub fn about() -> About {
    About {
        id: APP_ID,
        title: t!("Mail"),
    }
}

pub fn entries() -> Vec<Entry> {
    let login = match background::starts_with_login(about()) {
        true => t!("Do not start with the login"),
        false => t!("Start with the login"),
    };
    vec![
        Entry::new(OPEN, t!("Open")),
        Entry::new(WRITE, t!("Write a mail")),
        Entry::new(LOGIN, login),
        Entry::new(QUIT, t!("Quit")),
    ]
}

/// What a message says about new mail, and the mail a click opens.
pub fn message(new: &[Line]) -> Option<(String, String, String)> {
    let first = new.first()?;
    let subject = match first.subject.is_empty() {
        true => t!("(no subject)"),
        false => &first.subject,
    };
    let about = format!("{} {}", first.folder, first.id);
    if new.len() == 1 {
        return Some((first.who.clone(), subject.to_owned(), about));
    }
    let title = t!("{count} new mails", count = new.len());
    let body = format!("{}: {subject}", first.who);
    Some((title, body, about))
}

/// The folder and the mail a message was about.
fn told(about: &str) -> Option<(i64, i64)> {
    let (folder, mail) = about.split_once(' ')?;
    Some((folder.parse().ok()?, mail.parse().ok()?))
}

impl App {
    pub fn show_mail(&mut self, folder: i64, mail: i64) {
        self.named();
        self.leave_letter();
        (self.setup, self.doing, self.removing) = (None, None, false);
        // In the list of all inboxes it is, too.
        if self.mails.scope != Some(ListScope::Unified) || self.mails.search.finds() {
            self.mails.show(ListScope::Folder(folder));
        }
        self.by_itself = false;
        self.mails.choose(mail);
        self.arrange();
    }

    /// Something is there to be fetched while no window is.
    fn has_work(&self) -> bool {
        self.broken.is_none() && !self.accounts.all.is_empty()
    }
}

impl Ui {
    pub(super) fn stays(&self) -> bool {
        self.behind.is_some() && self.app.has_work()
    }

    /// The window goes, the mail keeps coming.
    pub(super) fn put_away(&mut self) {
        self.app.named();
        self.app.keep_letter();
        self.ask();
        self.window.put_away();
        self.wl.flush();
        niwoe_sys::heap::trim();
    }

    fn come_back(&mut self, token: Option<String>) {
        self.ends = false;
        self.window.show(&self.wl, &Look::load(), token);
    }

    pub(super) fn asked(&mut self, asked: Asked) {
        match asked {
            Asked::Show(words, token) => {
                self.come_back(token);
                if let Some(word) = words.first() {
                    self.link(word);
                }
            }
            Asked::Message(about) => {
                self.come_back(None);
                if let Some((folder, mail)) = told(&about) {
                    self.app.show_mail(folder, mail);
                }
            }
            Asked::Menu(OPEN) => self.come_back(None),
            Asked::Menu(WRITE) => {
                self.come_back(None);
                self.app.write_new(letter::Letter::default());
            }
            Asked::Menu(LOGIN) => {
                let on = !background::starts_with_login(about());
                if let Err(e) = background::start_with_login(about(), "niwoe-mail", on) {
                    tracing::warn!("autostart: {e}");
                }
                if let Some(behind) = &self.behind {
                    behind.entries(entries());
                }
            }
            Asked::Menu(_) => self.quit(),
        }
    }

    /// A `mailto:` link begins a mail, once the database is open.
    pub(super) fn link(&mut self, word: &str) {
        let Some(letter) = letter::from_link(word) else {
            return;
        };
        match self.app.desk.ready {
            true => self.app.write_new(letter),
            false => self.begins = Some(letter),
        }
    }

    pub(super) fn arrived(&self, new: &[Line]) {
        if let (Some(behind), Some((title, body, about))) = (&self.behind, message(new)) {
            behind.say(title, body, about);
        }
    }

    /// The sign in the bar says how many are unread.
    pub(super) fn count(&self) {
        let Some(behind) = &self.behind else { return };
        behind.title(match self.app.mails.unread() {
            0 => t!("Mail").to_owned(),
            count => t!("Mail · {count} unread", count = count),
        });
    }
}

pub type Behind = Option<Background>;

#[cfg(test)]
mod tests {
    use super::super::tests::{german, with_accounts};
    use super::super::tests_mails::lines;
    use super::*;

    #[test]
    fn several_mails_make_one_message_that_leads_to_the_newest() {
        german(|| {
            let new = lines(ListScope::Folder(1), 0..3, false).lines;
            assert_eq!(message(&[]), None);
            let (title, body, about) = message(&new[..1]).unwrap();
            assert_eq!((&*title, &*body), ("Anna Berger", "Treffen am Samstag"));
            assert_eq!(told(&about), Some((1, 0)));
            let (title, body, _) = message(&new).unwrap();
            assert_eq!(title, "3 neue Mails");
            assert_eq!(body, "Anna Berger: Treffen am Samstag");
        });
    }

    #[test]
    fn a_message_opens_its_mail_whatever_shows() {
        let mut app = with_accounts(&["erika@gmx.de"]);
        app.show_mail(11, 42);
        assert_eq!(app.mails.scope, Some(ListScope::Folder(11)));
        assert_eq!(app.mails.chosen, Some(42));
        app.mails.show(ListScope::Unified);
        app.show_mail(11, 43);
        assert_eq!(app.mails.scope, Some(ListScope::Unified));
        assert_eq!(app.mails.chosen, Some(43));
    }
}
