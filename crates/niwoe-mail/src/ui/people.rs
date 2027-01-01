//! The contacts: which ones show, which one is open, and where it all is.
//! Drawn in `render_people.rs`.

use niwoe_i18n::t;
use niwoe_mail::cal::people::{By, Contact, Day, Label};
use niwoe_mail::cal::Calendar;
use niwoe_mail::clean::check_url;
use niwoe_mail::letter::Letter;
use niwoe_scene::draw::line_height;
use niwoe_scene::field::{Edit, Field};
use niwoe_scene::input::{search_text, wrap};
use niwoe_scene::keys::{Key, Mods};
use niwoe_scene::kit::Rect;
use niwoe_scene::scroll::Scroll;
use niwoe_scene::{clock, scroll};
use niwoe_tokens::Input;
use niwoe_ui::effect::Symbol;

use super::app::{Action, App, Target, M};
use super::area::Area;
use super::mails::{panes, Panes, Want};
use super::search::Search;

/// A part of the contacts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Who {
    All,
    Book(i64),
    Search,
    /// One in the list.
    Contact(i64),
    /// A line of the open card.
    Row(usize),
    Back,
}

/// A line of the open card: what it is on the left, then what it says.
pub struct Row {
    /// Only at the first of its kind, which begins a ground of its own.
    pub sign: Option<Symbol>,
    pub label: String,
    pub lines: Vec<String>,
    /// Which way it is, if a press does something.
    pub way: Option<usize>,
    pub top: f32,
    pub height: f32,
}

/// Where the word and what it says begin, and how wide they are.
pub fn columns(width: f32) -> [(f32, f32); 2] {
    let pad = M.card_pad as f32;
    let word = 2.0 * pad + M.icon as f32;
    let wide = (M.label as f32).min((width - word) / 3.0);
    let said = word + wide + pad;
    // A sign at the end says what a press does.
    let room = width - said - 2.0 * pad - M.icon as f32;
    [(word, wide), (said, room)]
}

#[derive(Default)]
pub struct People {
    pub books: Vec<Calendar>,
    all: Vec<Contact>,
    /// Only what is in this one shows.
    pub book: Option<i64>,
    pub field: Field,
    /// Which ones of all show.
    shown: Vec<usize>,
    pub open: Option<i64>,
    pub rows: Vec<Row>,
    pub height: f32,
    pub list: Scroll,
    pub card: Scroll,
    /// This line of the card is in the clipboard.
    pub copied: Option<usize>,
}

impl People {
    pub fn shown(&self) -> impl Iterator<Item = &Contact> {
        self.shown.iter().filter_map(|i| self.all.get(*i))
    }

    pub fn contact(&self) -> Option<&Contact> {
        let id = self.open?;
        self.all.iter().find(|c| c.id == id)
    }

    fn look(&mut self) {
        let query = self.field.text.trim();
        let fits = |c: &Contact| self.book.is_none_or(|b| b == c.book) && c.has(query);
        let all = self.all.iter().enumerate();
        self.shown = all.filter(|(_, c)| fits(c)).map(|(i, _)| i).collect();
    }

    fn arrange(&mut self, width: f32) {
        let Some(contact) = self.contact() else {
            (self.rows, self.height) = (Vec::new(), 0.0);
            return;
        };
        let [_, (_, room)] = columns(width);
        let line = line_height(M.text);
        let mut rows = Vec::new();
        let mut last = None;
        let mut top = 0.0;
        let mut add = |sign, label: String, text: &str, way| {
            let said = text.lines().flat_map(|l| match l.trim().is_empty() {
                true => vec![String::new()],
                false => wrap(&parted(l, room), M.text, room),
            });
            let lines: Vec<String> = said.collect();
            let height = lines.len() as f32 * line + 2.0 * M.card_line as f32;
            let first = last.replace(sign) != Some(sign);
            if first && !rows.is_empty() {
                top += M.gap_small as f32;
            }
            rows.push(Row {
                sign: first.then_some(sign),
                label,
                lines,
                way,
                top,
                height,
            });
            top += height;
        };
        for (i, way) in contact.ways.iter().enumerate() {
            let (sign, kind) = match way.by {
                By::Mail => (Symbol::Mail, t!("Mail")),
                By::Phone => (Symbol::Phone, t!("Phone")),
                By::Chat => (Symbol::Send, t!("Chat")),
                By::Address => (Symbol::Home, t!("Address##contact")),
                By::Web => (Symbol::Globe, t!("Website")),
            };
            let label = label_word(&way.label).unwrap_or(kind);
            add(sign, label.into(), &way.value, Some(i));
        }
        if let Some(day) = contact.birthday {
            add(
                Symbol::Calendar,
                t!("Birthday").into(),
                &day_word(day),
                None,
            );
        }
        for (label, day) in &contact.days {
            let word = label_word(label).unwrap_or(t!("Date##contact"));
            add(Symbol::Calendar, word.into(), &day_word(*day), None);
        }
        for (label, name) in &contact.kin {
            let word = label_word(label).unwrap_or(t!("Related person"));
            add(Symbol::User, word.into(), name, None);
        }
        if !contact.nick.is_empty() && contact.nick != contact.name {
            add(Symbol::User, t!("Nickname").into(), &contact.nick, None);
        }
        if !contact.note.is_empty() {
            add(Symbol::TextLines, t!("Note").into(), &contact.note, None);
        }
        (self.rows, self.height) = (rows, top);
    }
}

/// With a space in every word that is wider than `room`, so that it goes on
/// in the next line and nothing of an address is missing.
fn parted(line: &str, room: f32) -> String {
    let fits = |s: &str| niwoe_ui::measure_text(s, M.text).0 as f32 <= room;
    let mut out: Vec<&str> = Vec::new();
    for mut word in line.split_whitespace() {
        while !fits(word) {
            let ends = word.char_indices().map(|(i, c)| (i + c.len_utf8(), c));
            let held = ends.take_while(|(end, _)| fits(&word[..*end]));
            let held: Vec<(usize, char)> = held.collect();
            let good = held.iter().rfind(|(_, c)| "@/.-_".contains(*c));
            let Some((end, _)) = good.or(held.last()) else {
                break;
            };
            let (now, then) = word.split_at(*end);
            out.push(now);
            word = then;
        }
        out.push(word);
    }
    out.join(" ")
}

fn label_word(label: &Label) -> Option<&str> {
    match label {
        Label::None => None,
        Label::Home => Some(t!("Private##contact")),
        Label::Work => Some(t!("Work")),
        Label::Mobile => Some(t!("Mobile")),
        Label::Fax => Some(t!("Fax")),
        Label::Known(word) => known_word(word),
        Label::Own(word) => Some(word),
    }
}

/// The words Apple has for a day and for people.
fn known_word(word: &str) -> Option<&'static str> {
    Some(match word {
        "Anniversary" => t!("Anniversary"),
        "Spouse" => t!("Spouse"),
        "Partner" => t!("Partner"),
        "Mother" => t!("Mother"),
        "Father" => t!("Father"),
        "Parent" => t!("Parent"),
        "Brother" => t!("Brother"),
        "Sister" => t!("Sister"),
        "Child" => t!("Child"),
        "Son" => t!("Son"),
        "Daughter" => t!("Daughter"),
        "Friend" => t!("Friend"),
        "Assistant" => t!("Assistant"),
        "Manager" => t!("Manager"),
        _ => return None,
    })
}

fn day_word((year, month, day): Day) -> String {
    if let Some(year) = year {
        return niwoe_i18n::date(year.into(), month.into(), day.into());
    }
    let month = clock::month_word(usize::from(month) - 1);
    t!("{month} {day}", month = month, day = day)
}

/// "MB" for Mara Beispiel.
pub fn initials(name: &str) -> String {
    let first = |w: &str| w.chars().next().filter(|c| c.is_alphanumeric());
    let mut all = name.split_whitespace().filter_map(first);
    let begin = all.next();
    let both = begin.into_iter().chain(all.next_back());
    both.flat_map(char::to_uppercase).collect()
}

pub fn name_of(contact: &Contact) -> &str {
    match contact.name.is_empty() {
        true => t!("(no name)"),
        false => &contact.name,
    }
}

impl App {
    pub fn open_people(&mut self) {
        self.area = Area::People;
        let none = self.accounts.all.iter().all(|a| a.contacts.is_none());
        self.show_links(none);
        self.mails.wants.push(Want::People);
    }

    pub fn books_are(&mut self, books: Vec<Calendar>) {
        // Nobody has to be asked for when there were and are none.
        if !books.is_empty() || !self.people.books.is_empty() {
            self.mails.wants.push(Want::People);
        }
        let gone = |id: &i64| !books.iter().any(|b| b.id == *id);
        self.people.book.take_if(|id| gone(id));
        self.people.books = books;
    }

    pub fn people_are(&mut self, all: Vec<Contact>) {
        self.people.all = all;
        if self.people.contact().is_none() {
            self.people.open = None;
        }
        self.people.look();
    }

    /// Its own name, or the account's where that says more.
    pub fn book_word<'a>(&'a self, book: &'a Calendar) -> &'a str {
        let mut others = self.people.books.iter().filter(|b| b.id != book.id);
        if !book.name.is_empty() && others.all(|b| b.name != book.name) {
            return &book.name;
        }
        let account = self.accounts.all.iter().find(|a| a.id == book.account);
        account.map_or(&book.name, |a| &a.address)
    }

    pub fn people_rows(&self) -> Vec<Target> {
        let books = &self.people.books;
        let mut rows = Vec::new();
        if !books.is_empty() {
            rows.push(Target::Who(Who::All));
        }
        if books.len() > 1 {
            rows.extend(books.iter().map(|b| Target::Who(Who::Book(b.id))));
        }
        rows
    }

    // ---- where things are ----

    pub fn people_panes(&self) -> Panes {
        panes(self.people.open.is_some(), self.width, self.height)
    }

    pub fn people_search(&self) -> Option<Rect> {
        let list = self.people_panes().list?;
        let (pad, y) = (M.side_pad as f32, list.y - Search::HEIGHT as f32);
        let h = Input::DEFAULT.small_field as f32;
        Some(Rect::new(list.x + pad, y, list.w - 2.0 * pad, h))
    }

    pub fn person(&self, i: usize, list: Rect) -> Rect {
        let (pad, h) = (M.side_pad as f32, M.contact as f32);
        let y = list.y + i as f32 * h - self.people.list.0;
        Rect::new(list.x + pad, y, list.w - 2.0 * pad, h)
    }

    fn people_height(&self) -> f32 {
        (self.people.shown.len() as i32 * M.contact + M.side_pad) as f32
    }

    /// The initials and the name over the lines of the card.
    pub fn card_head(&self) -> Option<Rect> {
        let r = self.people_panes().read?;
        let pad = M.pad as f32;
        let w = (r.w - 2.0 * pad).min(M.page_max as f32);
        Some(Rect::new(r.x + pad, r.y, w, M.initials_open as f32))
    }

    pub fn card_list(&self) -> Option<Rect> {
        let head = self.card_head()?;
        let y = head.bottom() + M.gap as f32;
        let h = self.height as f32 - M.side_pad as f32 - y;
        Some(Rect { y, h, ..head })
    }

    pub fn arrange_people(&mut self) {
        if self.area != Area::People {
            return;
        }
        if let Some(r) = self.people_panes().list {
            let height = self.people_height();
            self.people.list.by(0.0, r.h, height);
        }
        if let Some(r) = self.card_list() {
            self.people.arrange(r.w);
            let height = self.people.height;
            self.people.card.by(0.0, r.h, height);
        }
    }

    pub fn people_at(&self, x: f64, y: f64) -> Target {
        let hit = |r: Rect| r.contains(x, y);
        if self.links.on {
            return self.links_at(x, y);
        }
        let all = self.people_panes();
        if all.list.is_none() && hit(self.back()) {
            return Target::Who(Who::Back);
        }
        if self.people_search().is_some_and(hit) {
            return Target::Who(Who::Search);
        }
        if let Some(list) = all.list.filter(|r| hit(*r)) {
            let i = ((y as f32 - list.y + self.people.list.0) / M.contact as f32) as usize;
            let contact = self.people.shown().nth(i);
            let contact = contact.filter(|_| hit(self.person(i, list)));
            return contact.map_or(Target::Ground, |c| Target::Who(Who::Contact(c.id)));
        }
        let Some(r) = self.card_list().filter(|r| hit(*r)) else {
            return Target::Ground;
        };
        let at = y as f32 - r.y + self.people.card.0;
        let mut rows = self.people.rows.iter();
        let row = rows.position(|r| at >= r.top && at < r.top + r.height && r.way.is_some());
        row.map_or(Target::Ground, |i| Target::Who(Who::Row(i)))
    }

    // ---- what a press does ----

    pub fn use_who(&mut self, what: Who) {
        match what {
            Who::All | Who::Book(_) => {
                self.links.on = false;
                self.people.book = match what {
                    Who::Book(id) => Some(id),
                    _ => None,
                };
                self.look_again();
            }
            Who::Search => {}
            Who::Contact(id) => self.open_contact(Some(id)),
            Who::Back => self.open_contact(None),
            Who::Row(i) => self.use_row(i),
        }
        self.arrange();
    }

    fn open_contact(&mut self, id: Option<i64>) {
        let people = &mut self.people;
        (people.open, people.copied) = (id, None);
        people.card = Scroll::default();
    }

    /// Writes a mail, opens a page; anything else goes into the clipboard.
    fn use_row(&mut self, i: usize) {
        let way = self.people.rows.get(i).and_then(|r| r.way);
        let contact = self.people.contact();
        let Some(way) = way.and_then(|w| contact?.ways.get(w)).cloned() else {
            return;
        };
        match way.by {
            By::Mail => self.write_to(way.value),
            By::Web if self.open_page(&way.value) => {}
            _ => {
                self.people.copied = Some(i);
                self.mails.wants.push(Want::Copy(way.value));
            }
        }
    }

    fn write_to(&mut self, to: String) {
        self.write_new(Letter {
            to,
            ..Letter::default()
        });
    }

    fn open_page(&mut self, address: &str) -> bool {
        let whole = match address.contains("://") {
            true => address.to_owned(),
            false => format!("https://{address}"),
        };
        let good = check_url(&whole);
        if let Ok(url) = &good {
            self.mails.wants.push(Want::Open(url.url.clone()));
        }
        good.is_ok()
    }

    pub fn press_people(&mut self, x: f64, extend: bool) {
        if let Some(place) = self.people_search() {
            let from = search_text(place).x;
            let size = Input::DEFAULT.text;
            self.people.field.click(x as f32 - from, size, extend);
        }
    }

    fn look_again(&mut self) {
        self.people.list = Scroll::default();
        self.people.look();
    }

    pub fn people_pasted(&mut self, text: &str) {
        let line: String = text.trim().chars().filter(|c| !c.is_control()).collect();
        self.people.field.insert(&line);
        self.look_again();
        self.arrange();
    }

    pub fn people_wheel(&mut self, steps: f64, x: f64) -> bool {
        let (way, all) = (scroll::way(steps), self.people_panes());
        if self.links.on {
            return false;
        }
        match (all.list, self.card_list()) {
            (Some(r), _) if x < f64::from(r.right()) => {
                let height = self.people_height();
                self.people.list.by(way, r.h, height)
            }
            (_, Some(r)) => {
                let height = self.people.height;
                self.people.card.by(way, r.h, height)
            }
            _ => false,
        }
    }

    /// The field over the list always has the keyboard.
    pub fn people_key(&mut self, key: Key, mods: Mods, text: &str) -> Action {
        if key == Key::F5 {
            self.mails.wants.push(Want::DatesAgain);
            return Action::Redraw;
        }
        if self.links.on {
            if key != Key::Escape {
                return Action::None;
            }
            self.links.on = false;
            return Action::Redraw;
        }
        let list = self.people_panes().list;
        match key {
            Key::Escape if list.is_none() => self.open_contact(None),
            Key::Escape => {
                self.people.field = Field::default();
                self.look_again();
            }
            Key::Up | Key::Down => self.next_contact(key == Key::Down),
            Key::Enter => {
                let to = self.people.contact().and_then(|c| c.mails().next());
                if let Some(to) = to.map(str::to_owned) {
                    self.write_to(to);
                }
            }
            _ if list.is_none() => return Action::None,
            Key::Char('f') if mods.ctrl => self.people.field.select_all(),
            Key::Char('v') if mods.ctrl => return Action::Paste,
            _ => match self.people.field.key(key, mods, text) {
                Edit::Changed => self.look_again(),
                Edit::Moved => {}
                _ => return Action::None,
            },
        }
        self.arrange();
        Action::Redraw
    }

    fn next_contact(&mut self, down: bool) {
        let open = self.people.open;
        let at = open.and_then(|id| self.people.shown().position(|c| c.id == id));
        let to = match (at, down) {
            (None, _) => 0,
            (Some(at), true) => at + 1,
            (Some(at), false) => at.saturating_sub(1),
        };
        let Some(id) = self.people.shown().nth(to).map(|c| c.id) else {
            return;
        };
        self.open_contact(Some(id));
        if let Some(r) = self.people_panes().list {
            let top = (to as i32 * M.contact) as f32;
            self.people.list.show(top, top + M.contact as f32, r.h);
        }
    }
}
