//! The page that connects the calendars or the contacts of the accounts.

use std::collections::HashMap;

use niwoe_i18n::t;
use niwoe_mail::accounts::Account;
use niwoe_mail::cal::place::Place;
use niwoe_mail::cal::{Kind, State};
use niwoe_scene::draw::line_height;
use niwoe_scene::input::{button_width, wrap};
use niwoe_scene::kit::Rect;
use niwoe_tokens::Input;

use super::app::{App, Target, M};
use super::area::Area;
use super::mails::Want;

/// What can be pressed there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Join {
    /// Opens the page.
    Page,
    Connect(usize),
    Disconnect(usize),
    Again,
}

#[derive(Default)]
pub struct Links {
    /// The page shows.
    pub on: bool,
    pub states: HashMap<(u32, Kind), State>,
    /// Where an account has them; `None` while it is looked for.
    pub places: HashMap<(u32, Kind), Option<Place>>,
}

impl App {
    /// What the area that shows is about.
    pub fn kind(&self) -> Kind {
        match self.area {
            Area::People => Kind::People,
            Area::Mail | Area::Dates => Kind::Dates,
        }
    }

    pub fn show_links(&mut self, on: bool) {
        let kind = self.kind();
        (self.links.on, self.dates.open) = (on, None);
        if !on {
            return;
        }
        for account in self.accounts.all.iter().filter(|a| a.place(kind).is_none()) {
            if self.links.places.contains_key(&(account.id, kind)) {
                continue;
            }
            self.links.places.insert((account.id, kind), None);
            self.mails.wants.push(Want::FindPlace(account.id, kind));
        }
    }

    pub fn place_found(&mut self, id: u32, kind: Kind, place: Place) {
        self.links.places.insert((id, kind), Some(place));
    }

    pub fn use_link(&mut self, what: Join) {
        match what {
            Join::Page => self.show_links(true),
            Join::Connect(i) => self.connect(i),
            Join::Disconnect(i) => self.disconnect(i),
            Join::Again => self.mails.wants.push(Want::DatesAgain),
        }
    }

    fn connect(&mut self, i: usize) {
        let kind = self.kind();
        let place = |a: &Account| match self.links.places.get(&(a.id, kind)) {
            Some(Some(Place::At(url))) => Some(url.to_string()),
            _ => None,
        };
        let at = self.accounts.all.get(i).and_then(place);
        if let (Some(at), Some(account)) = (at, self.accounts.all.get_mut(i)) {
            account.set_place(kind, Some(at));
            self.links.states.insert((account.id, kind), State::Asking);
            self.mails.wants.push(Want::Staff);
        }
    }

    fn disconnect(&mut self, i: usize) {
        let kind = self.kind();
        if let Some(account) = self.accounts.all.get_mut(i) {
            account.set_place(kind, None);
            self.links.states.remove(&(account.id, kind));
            self.links.places.remove(&(account.id, kind));
            self.mails.wants.push(Want::Staff);
            self.show_links(true);
        }
    }

    /// What connecting means, and below it the accounts.
    pub fn links_note(&self) -> (Rect, Vec<String>) {
        let body = self.body();
        let w = body.w.min(M.card as f32);
        let said = match self.kind() {
            Kind::Dates => t!("NIWOE shows the appointments of your mail accounts. It asks the calendar server of the same provider, with the password of the account. There it changes only what you change here."),
            Kind::People => t!("NIWOE shows the contacts of your mail accounts. It asks the contacts server of the same provider, with the password of the account, and changes nothing there."),
        };
        let lines = wrap(said, M.text, w);
        let y = body.y + line_height(M.title) + M.gap_small as f32;
        let h = lines.len() as f32 * line_height(M.text);
        (Rect::new(body.x, y, w, h), lines)
    }

    pub fn links_account(&self, i: usize) -> Rect {
        let note = self.links_note().0;
        let (h, gap) = (M.server as f32, M.gap as f32);
        Rect::new(note.x, note.bottom() + gap + i as f32 * h, note.w, h)
    }

    /// The button of an account's row.
    pub fn link_button(&self, i: usize) -> Option<(Join, &'static str, Rect)> {
        let (kind, account) = (self.kind(), self.accounts.all.get(i)?);
        let (what, word) = match (
            account.place(kind),
            self.links.places.get(&(account.id, kind)),
        ) {
            (Some(_), _) => (Join::Disconnect(i), t!("Disconnect")),
            (None, Some(Some(Place::At(_)))) => (Join::Connect(i), t!("Connect")),
            _ => return None,
        };
        let r = self.links_account(i);
        let (w, h) = (button_width(word), Input::DEFAULT.button as f32);
        let x = r.right() - M.card_pad as f32 - w;
        Some((what, word, Rect::new(x, r.middle() - h / 2.0, w, h)))
    }

    /// Asks once more, when a provider did not answer.
    pub fn links_again(&self) -> Option<Rect> {
        let kind = self.kind();
        let mut all = self.links.states.iter();
        let stuck = all.any(|((_, k), s)| *k == kind && matches!(s, State::Stuck(_)));
        stuck.then(|| {
            let r = self.links_account(self.accounts.all.len());
            let (w, h) = (button_width(t!("Try again")), Input::DEFAULT.button as f32);
            Rect::new(r.x, r.y + M.gap as f32, w, h)
        })
    }

    pub fn links_at(&self, x: f64, y: f64) -> Target {
        let hit = |r: Rect| r.contains(x, y);
        let mut buttons = (0..self.accounts.all.len()).filter_map(|i| self.link_button(i));
        let button = buttons.find(|b| hit(b.2)).map(|b| b.0);
        let again = || self.links_again().filter(|r| hit(*r)).map(|_| Join::Again);
        button.or_else(again).map_or(Target::Ground, Target::Join)
    }
}
