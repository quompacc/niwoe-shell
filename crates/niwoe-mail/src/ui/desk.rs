//! Beginning, keeping and sending letters: what the window does with the
//! page of [`super::writing`].

use niwoe_i18n::t;
use niwoe_mail::letter::{self, Answer, Attached, Flaw, Letter};
use niwoe_mail::post::{sender, NoFile};
use niwoe_mail::store::{LetterLine, ListScope, Stage};
use niwoe_mail::sync::Connection;
use niwoe_scene::input::button_width;
use niwoe_scene::keys::{Key, Mods};
use niwoe_scene::kit::Rect;
use niwoe_scene::menu::item;
use niwoe_scene::window;
use niwoe_ui::effect::Symbol;

use super::app::{Action, App, M};
use super::area::Area;
use super::mails::Want;
use super::tools::Do;
use super::typing::Wish;
use super::writing::{flaw_word, new_id, stage_word, word, Spot, Writing};

/// The letters of the window.
#[derive(Default)]
pub struct Desk {
    /// Written, or not out yet.
    pub letters: Vec<LetterLine>,
    pub writing: Option<Writing>,
    /// The database is open: what is written can be kept.
    pub ready: bool,
    /// This one is to come from the database; `true`: a new answer.
    opening: Option<(i64, bool)>,
    /// This one was just handed over.
    sending: Option<i64>,
}

impl App {
    fn own(&self) -> Vec<String> {
        self.accounts
            .all
            .iter()
            .map(|a| a.address.clone())
            .collect()
    }

    /// The account a new mail goes out from: the one that is looked at.
    fn account_here(&self) -> Option<u32> {
        let folder = match self.mails.scope {
            Some(ListScope::Folder(id)) => Some(id),
            _ => {
                let open = self.mails.chosen.and_then(|id| self.mails.known(id));
                open.map(|l| l.folder)
            }
        };
        let holds = |id| {
            let mut all = self.mails.shelves.iter();
            all.find(|(_, s)| s.iter().any(|s| s.id == id))
                .map(|a| *a.0)
        };
        let here = folder.and_then(holds);
        here.or_else(|| self.account().map(|a| a.id))
    }

    pub fn write_new(&mut self, mut letter: Letter) {
        let Some(account) = self.account_here().filter(|_| self.desk.ready) else {
            return;
        };
        self.leave_letter();
        (letter.id, letter.account) = (new_id(), account);
        let mut writing = Writing::new(letter, false, false);
        writing.dirty = !writing.is_empty();
        self.start(writing);
    }

    fn start(&mut self, writing: Writing) {
        self.setup = None;
        self.removing = false;
        self.desk.writing = Some(writing);
        self.arrange();
    }

    pub fn answer(&mut self, mail: i64, how: Answer) {
        self.doing = None;
        self.leave_letter();
        let id = new_id();
        self.desk.opening = Some((id, true));
        let own = self.own();
        self.mails.wants.push(Want::Answer(mail, how, id, own));
    }

    pub fn open_letter(&mut self, id: i64) {
        if self.desk.writing.as_ref().is_some_and(|w| w.id == id) {
            return;
        }
        self.leave_letter();
        let line = self.desk.letters.iter().find(|l| l.id == id);
        if line.is_some_and(|l| l.stage == Stage::Leaves) {
            self.note = Some(t!("This mail is being sent right now."));
            return;
        }
        self.desk.opening = Some((id, false));
        self.mails.wants.push(Want::OpenLetter(id));
    }

    /// It came from the database.
    pub fn letter_came(&mut self, letter: Letter) {
        let Some((id, fresh)) = self.desk.opening.filter(|o| o.0 == letter.id) else {
            return;
        };
        self.desk.opening = None;
        let line = self.desk.letters.iter().find(|l| l.id == id);
        let said = line.and_then(|l| stage_word(l.stage, &l.why));
        let mut writing = Writing::new(letter, true, fresh);
        writing.said = said;
        self.start(writing);
    }

    pub fn no_answer(&mut self) {
        self.desk.opening = None;
        self.note = Some(t!("The mail could not be fetched."));
    }

    /// Something could not go out as it is: there it is again.
    pub fn not_sent(&mut self, letter: Letter, flaw: &Flaw) {
        self.desk.sending = None;
        // What is written meanwhile stays, too.
        self.leave_letter();
        let mut writing = Writing::new(letter, true, false);
        writing.said = Some(flaw_word(flaw));
        writing.dirty = true;
        self.start(writing);
    }

    /// The disk may be full: it is tried again.
    pub fn not_kept(&mut self, id: i64) {
        let word = t!("What you write cannot be kept at the moment. Is the disk full?");
        let writing = self.desk.writing.as_mut();
        if let Some(writing) = writing.filter(|w| w.id == id) {
            writing.dirty = true;
            writing.said = Some(word.into());
        } else {
            self.note = Some(word);
        }
    }

    pub fn letters_are(&mut self, letters: Vec<LetterLine>) {
        let still = |id: &i64| {
            let line = letters.iter().find(|l| l.id == *id);
            line.is_some_and(|l| l.stage == Stage::Written)
        };
        self.desk.sending = self.desk.sending.filter(still);
        let stays = |l: &LetterLine| matches!(l.stage, Stage::Failed | Stage::Unsure);
        let left = |l: &&LetterLine| matches!(l.stage, Stage::Waits | Stage::Leaves);
        let mut were = self.desk.letters.iter().filter(left);
        if were.any(|w| letters.iter().any(|l| l.id == w.id && stays(l))) {
            self.note = Some(t!(
                "A mail did not go out. It is on the left, with the reason."
            ));
        }
        self.desk.letters = letters;
    }

    pub fn files_are(&mut self, id: i64, files: Vec<Attached>, why: Option<NoFile>) {
        let Some(writing) = self.desk.writing.as_mut().filter(|w| w.id == id) else {
            return;
        };
        (writing.files, writing.reads) = (files, false);
        writing.said = why.map(|why| match why {
            NoFile::TooLarge => flaw_word(&Flaw::TooLarge),
            NoFile::Unreadable => t!("The file could not be read.").into(),
        });
    }

    /// Hand to the database what is not there yet.
    pub fn keep_letter(&mut self) {
        let Some(writing) = &mut self.desk.writing else {
            return;
        };
        if std::mem::take(&mut writing.dirty) {
            writing.kept = true;
            self.mails.wants.push(Want::Save(writing.letter()));
        }
    }

    /// Away from the page; what was written stays.
    /// And the calendar: something else is to show.
    pub fn leave_letter(&mut self) {
        self.area = Area::Mail;
        self.desk.opening = None;
        let Some(writing) = &self.desk.writing else {
            return;
        };
        if writing.is_empty() {
            if writing.kept {
                self.mails.wants.push(Want::DropLetter(writing.id));
            }
        } else {
            self.keep_letter();
        }
        self.desk.writing = None;
    }

    /// Whether closing now would break off sending.
    pub fn sends(&self) -> bool {
        let connected = |account: u32| {
            let state = self.states.get(&account);
            state.is_some_and(|s| s.connection == Connection::Connected)
        };
        let leaves = |l: &LetterLine| match l.stage {
            Stage::Leaves => true,
            Stage::Waits => connected(l.account),
            _ => false,
        };
        self.desk.sending.is_some() || self.desk.letters.iter().any(leaves)
    }

    pub fn send_letter(&mut self) {
        let Some(writing) = &mut self.desk.writing else {
            return;
        };
        let letter = writing.letter();
        let account = self.accounts.all.iter().find(|a| a.id == letter.account);
        let Some(account) = account.filter(|_| !writing.reads) else {
            return;
        };
        if let Err(flaw) = letter::check(&letter) {
            writing.said = Some(flaw_word(&flaw));
            writing.focus = Spot::To;
            self.arrange();
            return;
        }
        let from = sender(&account.address, &account.name);
        self.desk.sending = Some(letter.id);
        self.mails.wants.push(Want::Send(letter, from));
        self.desk.writing = None;
        self.arrange();
    }

    // ---- where things are ----

    /// Where the page is: in the place of the open mail, or of everything.
    pub fn writing_pane(&self) -> Rect {
        let whole = Rect::new(
            M.side as f32,
            M.head as f32,
            (self.width - M.side) as f32,
            (self.height - M.head) as f32,
        );
        let panes = self.mails.panes(self.width, self.height);
        match (self.mails.scope, panes.list, panes.read) {
            (Some(_), Some(_), Some(read)) => read,
            _ => whole,
        }
    }

    pub fn arrange_letter(&mut self) {
        let pane = self.writing_pane();
        let several = self.accounts.all.len() > 1;
        if let Some(writing) = &mut self.desk.writing {
            writing.arrange(pane, several);
        }
    }

    /// The parts in the head, over the page.
    pub fn letter_tools(&self) -> Vec<(Spot, Rect)> {
        let pane = self.writing_pane();
        let own = window::places(self.frame, self.width as f32);
        let own = own.map(|(_, r)| r.x).fold(self.width as f32, f32::min);
        let side = M.row as f32;
        let y = self.back().y;
        let mut x = own - M.gap as f32;
        let mut left = |w: f32| {
            x -= w;
            let r = Rect::new(x, y, w, side);
            x -= M.line_gap as f32;
            r
        };
        let send = left(button_width(word(Spot::Send)));
        left(0.0);
        vec![
            (Spot::Send, send),
            (Spot::Discard, left(side)),
            (Spot::Attach, left(side)),
            (
                Spot::Back,
                Rect::new(pane.x + M.side_pad as f32, y, side, side),
            ),
        ]
    }

    /// The part at a place; `None` beside the page.
    pub fn spot_at(&self, x: f64, y: f64) -> Option<Option<Spot>> {
        let writing = self.desk.writing.as_ref()?;
        let head = self.letter_tools();
        if let Some((spot, _)) = head.iter().find(|(_, r)| r.contains(x, y)) {
            return Some(Some(*spot));
        }
        let pane = self.writing_pane();
        if !pane.contains(x, y) {
            return None;
        }
        let (x, y) = (x - f64::from(pane.x), y - f64::from(pane.y));
        let y = y + f64::from(writing.scroll.0);
        let hit = writing.places.iter().find(|(_, r)| r.contains(x, y));
        Some(hit.map(|(spot, _)| *spot))
    }

    // ---- what is done ----

    /// The pointer went down on a field, or goes on with the button held.
    pub fn point(&mut self, spot: Spot, x: f64, y: f64, extend: bool) {
        let pane = self.writing_pane();
        if let Some(writing) = &mut self.desk.writing {
            writing.click(spot, x as f32 - pane.x, y as f32 - pane.y, extend);
            if extend {
                writing.show_caret(pane);
            }
        }
    }

    pub fn use_spot(&mut self, spot: Spot) {
        let below = self.letter_tools().into_iter().find(|(s, _)| *s == spot);
        let below = below.map_or((0.0, 0.0), |(_, r)| (r.x, r.bottom() + M.line_gap as f32));
        let pane = self.writing_pane();
        let Some(writing) = &mut self.desk.writing else {
            return;
        };
        match spot {
            Spot::Copies => {
                writing.copies = true;
                writing.focus = Spot::Cc;
            }
            Spot::File(id) => {
                writing.files.retain(|f| f.id != id);
                let letter = writing.id;
                self.mails.wants.push(Want::Detach(letter, id));
            }
            Spot::Back => self.leave_letter(),
            Spot::Send => self.send_letter(),
            Spot::Attach => {
                // It has to be there before a file can go with it.
                writing.changed();
                let id = writing.id;
                self.keep_letter();
                self.mails.wants.push(Want::Attach(id));
            }
            Spot::Discard if writing.is_empty() => self.discard(),
            Spot::Discard => {
                let sure = item(Do::Discard, Symbol::Trash, t!("Throw this mail away"));
                self.offer(0, vec![sure], below);
            }
            Spot::From => {
                let at = writing.place(Spot::From).unwrap_or_default();
                let y = pane.y + at.bottom() - writing.scroll.0;
                let all = self.accounts.all.iter();
                let all = all.map(|a| item(Do::From(a.id), Symbol::User, a.address.clone()));
                self.offer(0, all.collect(), (pane.x + at.x, y));
            }
            Spot::To | Spot::Cc | Spot::Bcc | Spot::Subject | Spot::Text => {}
        }
        self.arrange();
    }

    pub fn discard(&mut self) {
        self.doing = None;
        if let Some(writing) = self.desk.writing.take().filter(|w| w.kept) {
            self.mails.wants.push(Want::DropLetter(writing.id));
        }
    }

    pub fn send_from(&mut self, account: u32) {
        self.doing = None;
        if let Some(writing) = &mut self.desk.writing {
            writing.account = account;
            writing.changed();
        }
    }

    pub fn letter_key(&mut self, key: Key, mods: Mods, text: &str) -> Action {
        let Some(writing) = &mut self.desk.writing else {
            return Action::None;
        };
        let wish = writing.key(key, mods, text);
        match wish {
            Wish::None => return Action::None,
            Wish::Paste => return Action::Paste,
            Wish::Copy(text) => {
                self.arrange();
                return Action::Copy(text);
            }
            Wish::Leave => self.leave_letter(),
            Wish::Send => self.send_letter(),
            Wish::Redraw => {}
        }
        self.after_typing();
        Action::Redraw
    }

    /// The lines are others, and the caret stays in sight.
    pub fn after_typing(&mut self) {
        self.arrange();
        let pane = self.writing_pane();
        if let Some(writing) = &mut self.desk.writing {
            writing.show_caret(pane);
        }
    }
}
