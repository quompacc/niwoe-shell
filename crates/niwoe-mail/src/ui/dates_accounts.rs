//! The page that connects the calendars of the accounts.

use niwoe_i18n::t;
use niwoe_mail::accounts::Account;
use niwoe_mail::cal::place::Place;
use niwoe_mail::cal::State;
use niwoe_scene::draw::line_height;
use niwoe_scene::input::{button_width, wrap};
use niwoe_scene::kit::Rect;
use niwoe_tokens::Input;

use super::app::{App, M};
use super::dates::When;
use super::mails::Want;

impl App {
    pub fn show_accounts(&mut self, on: bool) {
        (self.dates.accounts, self.dates.open) = (on, None);
        if !on {
            return;
        }
        for account in self.accounts.all.iter().filter(|a| a.calendar.is_none()) {
            if self.dates.places.contains_key(&account.id) {
                continue;
            }
            self.dates.places.insert(account.id, None);
            self.mails.wants.push(Want::FindDates(account.id));
        }
    }

    pub fn dates_found(&mut self, id: u32, place: Place) {
        self.dates.places.insert(id, Some(place));
    }

    pub fn connect_dates(&mut self, i: usize) {
        let place = |a: &Account| match self.dates.places.get(&a.id) {
            Some(Some(Place::At(url))) => Some(url.to_string()),
            _ => None,
        };
        let at = self.accounts.all.get(i).and_then(place);
        if let (Some(at), Some(account)) = (at, self.accounts.all.get_mut(i)) {
            account.calendar = Some(at);
            self.dates.states.insert(account.id, State::Asking);
            self.mails.wants.push(Want::Staff);
        }
    }

    pub fn disconnect_dates(&mut self, i: usize) {
        if let Some(account) = self.accounts.all.get_mut(i) {
            account.calendar = None;
            self.dates.states.remove(&account.id);
            self.dates.places.remove(&account.id);
            self.mails.wants.push(Want::Staff);
            self.show_accounts(true);
        }
    }

    /// What connecting means, and below it the accounts.
    pub fn dates_note(&self) -> (Rect, Vec<String>) {
        let body = self.body();
        let w = body.w.min(M.card as f32);
        let said = t!("NIWOE shows the appointments of your mail accounts. It asks the calendar server of the same provider, with the password of the account, and changes nothing there.");
        let lines = wrap(said, M.text, w);
        let y = body.y + line_height(M.title) + M.gap_small as f32;
        let h = lines.len() as f32 * line_height(M.text);
        (Rect::new(body.x, y, w, h), lines)
    }

    pub fn dates_account(&self, i: usize) -> Rect {
        let note = self.dates_note().0;
        let (h, gap) = (M.server as f32, M.gap as f32);
        Rect::new(note.x, note.bottom() + gap + i as f32 * h, note.w, h)
    }

    /// The button of an account's row.
    pub fn dates_button(&self, i: usize) -> Option<(When, &'static str, Rect)> {
        let account = self.accounts.all.get(i)?;
        let (what, word) = match (&account.calendar, self.dates.places.get(&account.id)) {
            (Some(_), _) => (When::Disconnect(i), t!("Disconnect")),
            (None, Some(Some(Place::At(_)))) => (When::Connect(i), t!("Connect")),
            _ => return None,
        };
        let r = self.dates_account(i);
        let (w, h) = (button_width(word), Input::DEFAULT.button as f32);
        let x = r.right() - M.card_pad as f32 - w;
        Some((what, word, Rect::new(x, r.middle() - h / 2.0, w, h)))
    }

    /// Asks once more, when a provider did not answer.
    pub fn dates_again(&self) -> Option<Rect> {
        let stuck = |s: &State| matches!(s, State::Stuck(_));
        self.dates.states.values().any(stuck).then(|| {
            let r = self.dates_account(self.accounts.all.len());
            let (w, h) = (button_width(t!("Try again")), Input::DEFAULT.button as f32);
            Rect::new(r.x, r.y + M.gap as f32, w, h)
        })
    }
}
