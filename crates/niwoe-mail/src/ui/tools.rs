//! What can be done with a mail: the buttons over the open one, the menu of
//! the right button, and the word when the provider refuses.

use niwoe_i18n::t;
use niwoe_mail::cal::change::Every;
use niwoe_mail::clean::{check_url, LinkVerdict};
use niwoe_mail::desk::{Line, Shelf};
use niwoe_mail::letter::{self, Answer};
use niwoe_mail::net::Role;
use niwoe_mail::store::Change;
use niwoe_scene::kit::Rect;
use niwoe_scene::menu::{item, Item, Menu};
use niwoe_scene::window;
use niwoe_ui::effect::Symbol;

use super::app::{Action, App, Target, M};
use super::mails::{shelf_word, Mails, Want};

/// An entry of the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Do {
    Change(Change),
    Answer(Answer),
    /// Throw the open letter away.
    Discard,
    /// Send it from this account.
    From(u32),
    /// Opens the folders beside it.
    Folders,
    /// Into one of those.
    To(i64),
    /// Asks once more, in place.
    Erase,
    /// A link that looks like a trap.
    Follow(usize),
    /// What is marked, the whole text, the target of a link.
    Copy,
    CopyAll,
    CopyLink(usize),
    /// How often a new appointment takes place, and its calendar.
    Every(Option<Every>),
    Into(i64),
    /// Throw away what was typed of an appointment.
    DropPlan,
    /// Delete the open appointment; of a series only this one.
    DropDate(bool),
}

/// A button over the open mail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Answer(Answer),
    Unread,
    Flag,
    Move,
    Delete,
}

const TOOLS: [Tool; 7] = [
    Tool::Answer(Answer::Reply),
    Tool::Answer(Answer::ReplyAll),
    Tool::Answer(Answer::Forward),
    Tool::Unread,
    Tool::Flag,
    Tool::Move,
    Tool::Delete,
];

/// The menu of a mail.
pub struct Doing {
    pub mail: i64,
    pub menu: Menu<Do>,
    pub folders: Option<Menu<Do>>,
    at: (f32, f32),
}

impl Doing {
    pub fn at(&self, x: f64, y: f64) -> Option<Option<Do>> {
        let beside = self.folders.as_ref().and_then(|m| m.at(x, y));
        beside.or_else(|| self.menu.at(x, y))
    }

    /// The one the keys and the wheel go through.
    pub fn front(&mut self) -> &mut Menu<Do> {
        self.folders.as_mut().unwrap_or(&mut self.menu)
    }
}

fn change(change: Change, sign: Symbol, label: &str) -> Item<Do> {
    item(Do::Change(change), sign, label)
}

impl Mails {
    pub fn known(&self, id: i64) -> Option<&Line> {
        self.lines.iter().find(|l| l.id == id)
    }

    /// The folders of the account the mail is in, and that folder's role.
    fn around(&self, line: &Line) -> (&[Shelf], Option<Role>) {
        let holds = |all: &&Vec<Shelf>| all.iter().any(|s| s.id == line.folder);
        let all = self.shelves.values().find(holds);
        let all = all.map_or(&[][..], Vec::as_slice);
        let here = all.iter().find(|s| s.id == line.folder);
        (all, here.and_then(|s| s.role))
    }

    /// What deleting does with it: to the trash; for ever where it lies there
    /// already or there is none.
    fn away(&self, line: &Line) -> Change {
        let (all, role) = self.around(line);
        let trash = all.iter().find(|s| s.role == Some(Role::Trash));
        match trash.filter(|_| role != Some(Role::Trash)) {
            Some(trash) => Change::Move(trash.id),
            None => Change::Erase,
        }
    }

    fn entries(&self, line: &Line) -> Vec<Item<Do>> {
        let (all, role) = self.around(line);
        let to = |wanted| {
            let shelf = all.iter().find(|s| s.role == Some(wanted));
            shelf
                .filter(|s| s.id != line.folder)
                .map(|s| Change::Move(s.id))
        };
        let read = match line.unread {
            true => t!("Mark as read"),
            false => t!("Mark as unread"),
        };
        let flag = match line.flagged {
            true => t!("Remove the mark"),
            false => t!("Mark##mail"),
        };
        let answer = |how, sign, word: &str| item(Do::Answer(how), sign, word);
        let mut out = vec![
            answer(Answer::Reply, Symbol::Reply, t!("Reply")),
            answer(Answer::ReplyAll, Symbol::ReplyAll, t!("Reply to all")),
            answer(Answer::Forward, Symbol::Forward, t!("Forward")),
            None,
            change(Change::Seen(line.unread), Symbol::Mail, read),
            change(Change::Flagged(!line.flagged), Symbol::Bookmark, flag),
            None,
        ];
        if let Some(there) = to(Role::Archive) {
            out.push(change(there, Symbol::Archive, t!("Move to the archive")));
        }
        if let Some(mut entry) = item(Do::Folders, Symbol::Folder, t!("Move to")) {
            entry.more = true;
            out.push(Some(entry));
        }
        match (role, to(Role::Inbox), to(Role::Spam)) {
            (Some(Role::Spam), Some(inbox), _) => {
                out.push(change(inbox, Symbol::Shield, t!("This is not spam")));
            }
            (None | Some(Role::Inbox | Role::Archive), _, Some(spam)) => {
                out.push(change(spam, Symbol::Shield, t!("This is spam")));
            }
            _ => {}
        }
        out.push(None);
        let delete = match self.away(line) {
            Change::Erase => item(Do::Erase, Symbol::Trash, t!("Delete permanently")),
            trash => change(trash, Symbol::Trash, t!("Delete")),
        };
        out.push(delete.map(|mut entry| {
            entry.key = t!("Del");
            entry
        }));
        out
    }

    fn folders(&self, line: &Line) -> Vec<Item<Do>> {
        let others = self.around(line).0.iter().filter(|s| s.id != line.folder);
        let entry = |s: &Shelf| {
            let (name, sign) = shelf_word(s);
            // A menu has no levels; two may be called the same.
            let name = "  ".repeat(s.depth) + name;
            item(Do::To(s.id), sign, name)
        };
        others.map(entry).collect()
    }

    /// Carry it out here at once and ask for it at the provider.
    pub fn change(&mut self, id: i64, change: Change) {
        self.wants.push(Want::Change(id, change));
        let Some(at) = self.lines.iter().position(|l| l.id == id) else {
            return;
        };
        match change {
            Change::Seen(on) => self.lines[at].unread = !on,
            Change::Flagged(on) => self.lines[at].flagged = on,
            Change::Move(_) | Change::Erase => {
                self.lines.remove(at);
                self.gone = Some(at);
            }
        }
    }
}

impl App {
    fn size(&self) -> (f32, f32) {
        (self.width as f32, self.height as f32)
    }

    /// The buttons over the open mail, left of the window's own.
    pub fn tools(&self) -> Vec<(Tool, Rect)> {
        let open = self.mails.chosen.and_then(|id| self.mails.known(id));
        if !self.shows_mails() || open.is_none() || self.desk.writing.is_some() {
            return Vec::new();
        }
        let first = window::places(self.frame, self.width as f32);
        let own = first.map(|(_, r)| r.x).fold(self.width as f32, f32::min);
        let side = M.row as f32;
        let gap = (M.line_gap) as f32;
        let width = |n: usize| M.gap as f32 + n as f32 * (side + gap) - gap;
        // In a narrow window the menu has it.
        let start = self.back().right() + M.gap as f32;
        let all = own - width(TOOLS.len()) >= start;
        let seldom = Tool::Answer(Answer::ReplyAll);
        let tools: Vec<_> = TOOLS.into_iter().filter(|t| all || *t != seldom).collect();
        let mut x = own - width(tools.len());
        let y = self.back().y;
        let place = |tool| {
            let r = Rect::new(x, y, side, side);
            x += side + gap;
            (tool, r)
        };
        tools.into_iter().map(place).collect()
    }

    pub fn use_tool(&mut self, tool: Tool) {
        let line = self.mails.chosen.and_then(|id| self.mails.known(id));
        let Some(line) = line.cloned() else { return };
        let r = self.tools().into_iter().find(|(t, _)| *t == tool);
        let below = r.map_or((0.0, 0.0), |(_, r)| (r.x, r.bottom() + M.line_gap as f32));
        match tool {
            Tool::Answer(how) => self.answer(line.id, how),
            Tool::Unread => self.change(line.id, Change::Seen(line.unread)),
            Tool::Flag => self.change(line.id, Change::Flagged(!line.flagged)),
            Tool::Move => self.offer(line.id, self.mails.folders(&line), below),
            Tool::Delete => self.delete(&line, below),
        }
    }

    pub fn offer(&mut self, mail: i64, items: Vec<Item<Do>>, at: (f32, f32)) {
        let menu = Menu::new(items, at, self.size());
        self.doing = Some(Doing {
            mail,
            menu,
            folders: None,
            at,
        });
    }

    /// To the trash, or the question whether for ever.
    fn delete(&mut self, line: &Line, at: (f32, f32)) {
        match self.mails.away(line) {
            Change::Erase => self.ask_erase(line.id, at),
            trash => self.change(line.id, trash),
        }
    }

    fn ask_erase(&mut self, mail: i64, at: (f32, f32)) {
        let word = t!("Really delete?");
        let sure = change(Change::Erase, Symbol::Trash, word);
        self.offer(mail, vec![sure], at);
    }

    /// A link was clicked. One that looks like a trap needs a second click.
    pub fn follow_link(&mut self, link: usize, at: (f32, f32)) {
        let (Some(target), Some(mail)) = (self.mails.link(link), self.mails.chosen) else {
            return;
        };
        if target.verdict == LinkVerdict::Plain {
            return self.go(link);
        }
        let host = check_url(&target.href).map(|u| u.display_host);
        let host = host.unwrap_or_default();
        let word = t!("Open {host} anyway", host = host);
        let sure = item(Do::Follow(link), Symbol::Warning, word);
        self.offer(mail, vec![sure], at);
    }

    fn go(&mut self, link: usize) {
        let Some(target) = self.mails.link(link).map(|l| l.href.clone()) else {
            return;
        };
        match letter::from_link(&target) {
            Some(letter) => self.write_new(letter),
            None => self.mails.wants.push(Want::Open(target)),
        }
    }

    /// The key for deleting.
    pub fn delete_key(&mut self) -> Action {
        let open = self.mails.chosen;
        let at = self.mails.lines.iter().position(|l| Some(l.id) == open);
        let Some(at) = at else { return Action::None };
        let line = self.mails.lines[at].clone();
        let panes = self.mails.panes(self.width, self.height);
        let place = match panes.list {
            Some(pane) => self.mails.line(at, pane),
            None => self.back(),
        };
        self.delete(&line, (place.x + M.pad as f32, place.middle()));
        Action::Redraw
    }

    pub fn change(&mut self, id: i64, change: Change) {
        self.doing = None;
        let was_open = self.mails.chosen == Some(id);
        self.mails.change(id, change);
        if let (Some(at), true) = (self.mails.gone.take(), was_open) {
            // On to the next one; in a narrow window back to the list.
            let beside = self.width >= M.side + M.list + M.read_min;
            let next = self.mails.lines.get(at).or(self.mails.lines.last());
            match next.map(|l| l.id).filter(|_| beside) {
                Some(next) => self.mails.choose(next),
                None => self.mails.close(),
            }
        }
        self.arrange();
    }

    /// The right button.
    pub fn right(&mut self, x: f64, y: f64) -> Action {
        self.doing = None;
        self.moved(x, y);
        let link = match self.touch.over {
            Target::Link(link) => Some(link),
            _ => None,
        };
        let (mail, items) = match self.touch.over {
            Target::Mail(id) => {
                let line = self.mails.known(id);
                (Some(id), line.map(|l| self.mails.entries(l)))
            }
            Target::Text | Target::Link(_) | Target::Ground => {
                (self.mails.chosen, self.text_menu(x, y, link))
            }
            _ => (None, None),
        };
        if let (Some(mail), Some(items)) = (mail, items) {
            self.offer(mail, items, (x as f32, y as f32));
            self.moved(x, y);
        }
        Action::Redraw
    }

    pub fn act(&mut self, what: Do) {
        let Some(doing) = &self.doing else { return };
        let (mail, at) = (doing.mail, doing.at);
        match what {
            Do::Change(change) => self.change(mail, change),
            Do::Answer(how) => self.answer(mail, how),
            Do::Discard => self.discard(),
            Do::From(account) => self.send_from(account),
            Do::To(folder) => self.change(mail, Change::Move(folder)),
            Do::Folders => self.show_folders(),
            Do::Every(every) => self.choose_every(every),
            Do::Into(calendar) => self.choose_calendar(calendar),
            Do::DropPlan => self.drop_plan(),
            Do::DropDate(only) => self.drop_date(only),
            Do::Erase => self.ask_erase(mail, at),
            Do::Copy | Do::CopyAll | Do::CopyLink(_) => {
                self.doing = None;
                match what {
                    Do::CopyLink(link) => self.mails.copy_link(link),
                    Do::CopyAll => self.mails.copy_all(),
                    _ => self.mails.copy_marked(),
                }
            }
            Do::Follow(link) => {
                self.doing = None;
                self.go(link);
            }
        }
    }

    pub fn show_folders(&mut self) {
        let size = self.size();
        let line = self.doing.as_ref().and_then(|d| self.mails.known(d.mail));
        let Some(items) = line.map(|l| self.mails.folders(l)) else {
            return;
        };
        if let Some(doing) = &mut self.doing {
            doing.folders = doing.menu.beside(Do::Folders, items, size);
        }
    }

    /// The folders open under the pointer and go with any other entry.
    pub fn follow(&mut self) {
        let Target::Do(what) = self.touch.over else {
            return;
        };
        match (what, &mut self.doing) {
            (Do::Folders, Some(doing)) if doing.folders.is_none() => self.show_folders(),
            (Do::Folders | Do::To(_), _) => {}
            (_, Some(doing)) => doing.folders = None,
            (_, None) => {}
        }
    }

    /// A key while the menu is open.
    pub fn menu_key(&mut self, key: niwoe_scene::keys::Key) -> Action {
        use niwoe_scene::keys::Key;
        let on = match self.touch.over {
            Target::Do(what) => Some(what),
            _ => None,
        };
        let Some(doing) = &mut self.doing else {
            return Action::None;
        };
        let to = match key {
            Key::Down | Key::Up => doing.front().step(on, key == Key::Down),
            Key::Enter | Key::Right if on == Some(Do::Folders) => {
                self.show_folders();
                let doing = self.doing.as_mut();
                doing.and_then(|d| d.front().step(None, true))
            }
            Key::Enter => {
                if let Some(what) = on {
                    self.act(what);
                }
                return Action::Redraw;
            }
            Key::Left if doing.folders.take().is_some() => Some(Do::Folders),
            Key::Escape => {
                self.doing = None;
                None
            }
            _ => return Action::None,
        };
        self.touch.to(to.map_or(Target::Ground, Target::Do));
        Action::Redraw
    }

    /// The provider refused.
    pub fn undone(&mut self, change: Change) {
        self.note = Some(match change {
            Change::Seen(_) | Change::Flagged(_) => t!("The provider refused the change."),
            Change::Move(_) => t!("The provider did not move the mail. It is back."),
            Change::Erase => t!("The provider did not delete the mail. It is back."),
        });
    }
}
