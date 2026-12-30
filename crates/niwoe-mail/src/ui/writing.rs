//! The page a mail is written on: its fields, where they are and what the
//! keys do there.

use std::ops::Range;
use std::time::{SystemTime, UNIX_EPOCH};

use niwoe_i18n::t;
use niwoe_mail::letter::{Attached, Flaw, Letter};
use niwoe_mail::net::{Refusal, Trouble};
use niwoe_mail::store::Stage;
use niwoe_scene::area;
use niwoe_scene::draw::line_height;
use niwoe_scene::field::{Edit, Field};
use niwoe_scene::input::{inner, wrap};
use niwoe_scene::keys::{Key, Mods};
use niwoe_scene::kit::Rect;
use niwoe_scene::scroll::Scroll;
use niwoe_tokens::Input;
use niwoe_ui::Scale;

use super::app::M;

const I: Input = Input::DEFAULT;
/// So many lines go by with a page key.
const LEAF: usize = 12;

/// A part of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    /// Which account it goes out from.
    From,
    To,
    /// Shows the fields for copies.
    Copies,
    Cc,
    Bcc,
    Subject,
    Text,
    /// Takes a file off.
    File(i64),
    // In the head:
    Back,
    Attach,
    Discard,
    Send,
}

/// What a key wants beyond the page.
#[derive(Debug, PartialEq, Eq)]
pub enum Wish {
    None,
    Redraw,
    Leave,
    Send,
    Paste,
    Copy(String),
}

/// The text as it was broken last.
#[derive(Default)]
struct Broken {
    text: String,
    room: f32,
    scale: Option<Scale>,
    lines: Vec<Range<usize>>,
}

pub struct Writing {
    pub id: i64,
    pub account: u32,
    pub to: Field,
    pub cc: Field,
    pub bcc: Field,
    pub subject: Field,
    pub text: Field,
    answers: Vec<String>,
    pub files: Vec<Attached>,
    pub focus: Spot,
    pub copies: bool,
    /// Why it did not go out, or cannot.
    pub said: Option<String>,
    /// Files are being read.
    pub reads: bool,
    /// Something is not kept yet.
    pub dirty: bool,
    /// It is in the database.
    pub kept: bool,
    /// An answer nobody has written anything into.
    fresh: bool,
    pub scroll: Scroll,
    broken: Broken,
    /// Where the parts are, from the top left of the pane, not scrolled.
    pub places: Vec<(Spot, Rect)>,
    /// The lines of `said`.
    pub note: (Rect, Vec<String>),
    pub height: f32,
}

/// A number for a new letter: the time, so that they stay in order.
pub fn new_id() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(1, |d| d.as_nanos() as i64)
}

/// What is typed or pasted into a line, or into the text.
fn plain(text: &str, lines: bool) -> String {
    let text = text.replace("\r\n", "\n").replace('\t', "    ");
    match lines {
        true => text
            .chars()
            .filter(|c| *c == '\n' || !c.is_control())
            .collect(),
        false => {
            let text = text.trim().replace('\n', " ");
            text.chars().filter(|c| !c.is_control()).collect()
        }
    }
}

impl Writing {
    /// `kept`: it came out of the database. `fresh`: an answer that was only
    /// begun.
    pub fn new(letter: Letter, kept: bool, fresh: bool) -> Writing {
        let mut text = Field::new(&letter.text);
        text.select(0, 0);
        Writing {
            id: letter.id,
            account: letter.account,
            focus: if letter.to.is_empty() {
                Spot::To
            } else {
                Spot::Text
            },
            copies: !(letter.cc.is_empty() && letter.bcc.is_empty()),
            to: Field::new(&letter.to),
            cc: Field::new(&letter.cc),
            bcc: Field::new(&letter.bcc),
            subject: Field::new(&letter.subject),
            text,
            answers: letter.answers,
            files: letter.files,
            said: None,
            reads: false,
            dirty: false,
            kept,
            fresh,
            scroll: Scroll::default(),
            broken: Broken::default(),
            places: Vec::new(),
            note: (Rect::default(), Vec::new()),
            height: 0.0,
        }
    }

    pub fn letter(&self) -> Letter {
        Letter {
            id: self.id,
            account: self.account,
            to: self.to.text.clone(),
            cc: self.cc.text.clone(),
            bcc: self.bcc.text.clone(),
            subject: self.subject.text.clone(),
            text: self.text.text.clone(),
            answers: self.answers.clone(),
            files: self.files.clone(),
        }
    }

    /// Nothing in it is worth keeping.
    pub fn is_empty(&self) -> bool {
        let fields = [&self.to, &self.cc, &self.bcc, &self.subject, &self.text];
        let typed = fields.iter().any(|f| !f.text.trim().is_empty());
        self.fresh || (!typed && self.files.is_empty())
    }

    pub fn changed(&mut self) {
        (self.dirty, self.fresh) = (true, false);
    }

    /// The fields that show, in their order.
    pub fn fields(&self) -> Vec<Spot> {
        match self.copies {
            true => vec![Spot::To, Spot::Cc, Spot::Bcc, Spot::Subject, Spot::Text],
            false => vec![Spot::To, Spot::Subject, Spot::Text],
        }
    }

    pub fn field(&self, spot: Spot) -> Option<&Field> {
        match spot {
            Spot::To => Some(&self.to),
            Spot::Cc => Some(&self.cc),
            Spot::Bcc => Some(&self.bcc),
            Spot::Subject => Some(&self.subject),
            Spot::Text => Some(&self.text),
            _ => None,
        }
    }

    fn field_mut(&mut self, spot: Spot) -> Option<&mut Field> {
        match spot {
            Spot::To => Some(&mut self.to),
            Spot::Cc => Some(&mut self.cc),
            Spot::Bcc => Some(&mut self.bcc),
            Spot::Subject => Some(&mut self.subject),
            Spot::Text => Some(&mut self.text),
            _ => None,
        }
    }

    pub fn place(&self, spot: Spot) -> Option<Rect> {
        let place = self.places.iter().find(|(s, _)| *s == spot);
        place.map(|(_, r)| *r)
    }

    pub fn lines(&self) -> &[Range<usize>] {
        &self.broken.lines
    }

    // ---- where things are ----

    /// How wide the names beside the fields are.
    pub fn label() -> f32 {
        let words = [Spot::From, Spot::To, Spot::Cc, Spot::Bcc, Spot::Subject];
        let widths = words.map(|s| niwoe_ui::measure_text(word(s), M.text).0 as f32);
        widths.into_iter().fold(0.0, f32::max) + M.gap_small as f32
    }

    pub fn arrange(&mut self, pane: Rect, several: bool) {
        let (pad, gap) = (M.pad as f32, M.gap_small as f32);
        let (row, label) = (I.small_field as f32, Writing::label());
        let room = pane.w - 2.0 * pad;
        self.places.clear();
        let mut y = 0.0;

        let said = self.said.as_deref().unwrap_or_default();
        let sign = M.icon as f32 + M.row_pad as f32;
        let lines = wrap(said, M.text, room - sign);
        let h = lines.len() as f32 * line_height(M.text);
        self.note = (Rect::new(pad, y, room, h), lines);
        if h > 0.0 {
            y += h + gap;
        }
        let mut spots = self.fields();
        spots.pop();
        if several {
            spots.insert(0, Spot::From);
        }
        for spot in spots {
            let mut r = Rect::new(pad + label, y, room - label, row);
            if spot == Spot::To && !self.copies {
                let w = niwoe_scene::input::button_width(word(Spot::Copies));
                r.w -= w + gap;
                let more = Rect::new(r.right() + gap, y, w, row);
                self.places.push((Spot::Copies, more));
            }
            self.places.push((spot, r));
            y += row + gap;
        }
        for file in &self.files {
            let h = M.row as f32;
            let r = Rect::new(pad + room - h, y, h, h);
            self.places.push((Spot::File(file.id), r));
            y += h;
        }
        if !self.files.is_empty() || self.reads {
            y += gap;
        }
        let mut r = Rect::new(pad, y, room, 0.0);
        self.break_text(inner(r).w);
        r.h = area::height(self.broken.lines.len()).max(pane.h - y - pad);
        self.places.push((Spot::Text, r));
        self.height = r.bottom() + pad;
        self.scroll.by(0.0, pane.h, self.height);
    }

    fn break_text(&mut self, room: f32) {
        let scale = Some(niwoe_ui::scale::current());
        let text = &self.text.text;
        let old = &mut self.broken;
        if (old.room, old.scale) != (room, scale) {
            old.lines = area::lines(text, room);
            (old.room, old.scale) = (room, scale);
        } else if old.text != *text {
            old.lines = area::again(text, room, (&old.text, &old.lines));
        } else {
            return;
        }
        old.text.clone_from(text);
    }

    /// Scroll so that the caret is seen.
    pub fn show_caret(&mut self, pane: Rect) {
        let Some(mut r) = self.place(self.focus) else {
            return;
        };
        if self.focus == Spot::Text {
            let (i, _) = area::caret(&self.text.text, self.lines(), self.text.caret);
            let line = line_height(I.text);
            r.y += i as f32 * line;
            r.h = area::height(1);
        }
        self.scroll.show(r.y, r.bottom(), pane.h);
    }

    // ---- what is done ----

    /// Put the caret where the pointer is; `x`, `y` within the pane.
    pub fn click(&mut self, spot: Spot, x: f32, y: f32, extend: bool) {
        let Some(place) = self.place(spot) else {
            return;
        };
        self.focus = spot;
        let r = inner(place);
        let dx = x - r.x;
        if spot == Spot::Text {
            let dy = y + self.scroll.0 - r.y - I.pad as f32;
            let to = area::nearest(&self.text.text, self.lines(), dx, dy);
            self.text.caret = to;
            if !extend {
                self.text.anchor = to;
            }
        } else if let Some(field) = self.field_mut(spot) {
            field.click(dx, I.text, extend);
        }
    }

    pub fn pasted(&mut self, text: &str) {
        let focus = self.focus;
        // Addresses often come one below the other.
        let people = matches!(focus, Spot::To | Spot::Cc | Spot::Bcc);
        let text = match people {
            true => plain(&text.trim().replace('\n', ", "), false),
            false => plain(text, focus == Spot::Text),
        };
        if let Some(field) = self.field_mut(focus) {
            field.insert(&text);
            self.changed();
        }
    }

    fn step(&mut self, back: bool) {
        let all = self.fields();
        let now = all.iter().position(|s| *s == self.focus).unwrap_or(0);
        let by = if back { all.len() - 1 } else { 1 };
        self.focus = all[(now + by) % all.len()];
        if self.focus != Spot::Text {
            if let Some(field) = self.field_mut(self.focus) {
                field.select_all();
            }
        }
    }

    pub fn key(&mut self, key: Key, mods: Mods, text: &str) -> Wish {
        let long = self.focus == Spot::Text;
        match key {
            Key::Escape => return Wish::Leave,
            Key::Enter if mods.ctrl => return Wish::Send,
            Key::Enter | Key::Tab if !long || key == Key::Tab => {
                self.step(mods.shift);
                return Wish::Redraw;
            }
            Key::Char('v') if mods.ctrl => return Wish::Paste,
            Key::Char('c' | 'x') if mods.ctrl => {
                let Some(field) = self.field_mut(self.focus) else {
                    return Wish::None;
                };
                let held = field.selected().to_owned();
                if held.is_empty() {
                    return Wish::None;
                }
                if key == Key::Char('x') {
                    field.insert("");
                    self.changed();
                }
                return Wish::Copy(held);
            }
            _ => {}
        }
        let edit = if long {
            let place = self.place(Spot::Text).unwrap_or_default();
            let at = (&self.broken.lines[..], inner(place).w);
            let one = |k, field: &mut Field| area::key(field, at, k, mods, text);
            match key {
                Key::PageUp | Key::PageDown => {
                    let to = [Key::Down, Key::Up][usize::from(key == Key::PageUp)];
                    for _ in 0..LEAF {
                        one(to, &mut self.text);
                    }
                    Edit::Moved
                }
                _ => one(key, &mut self.text),
            }
        } else {
            let field = self.field_mut(self.focus);
            field.map_or(Edit::Pass, |f| f.key(key, mods, text))
        };
        match edit {
            Edit::Pass => return Wish::None,
            Edit::Moved => {}
            Edit::Changed => self.changed(),
        }
        Wish::Redraw
    }
}

/// The name beside a field, or on a button.
pub fn word(spot: Spot) -> &'static str {
    match spot {
        Spot::From => t!("From##mail"),
        Spot::To => t!("To##mail"),
        Spot::Copies | Spot::Cc => t!("Copy##mail"),
        Spot::Bcc => t!("Blind copy"),
        Spot::Subject => t!("Subject"),
        Spot::Send => t!("Send"),
        _ => "",
    }
}

pub fn flaw_word(flaw: &Flaw) -> String {
    match flaw {
        Flaw::Nobody => t!("It is not said yet who gets this mail.").into(),
        Flaw::Address(a) => t!("“{address}” is no mail address.", address = a),
        Flaw::TooMany => t!("At most 100 people and 20 files go with one mail.").into(),
        Flaw::TooLarge => {
            t!("The files are too large: providers take 25 MB at most, on the way that is about 18 MB of files.").into()
        }
        Flaw::Odd => t!("This mail could not be put together.").into(),
    }
}

/// Why a letter is still here.
pub fn stage_word(stage: Stage, why: &str) -> Option<String> {
    if stage == Stage::Unsure {
        let word = t!("It is not clear whether this mail arrived: the connection broke at the last moment. Look into “Sent” before you send it again.");
        return Some(word.into());
    }
    let why = Refusal::named(why).filter(|_| stage == Stage::Failed)?;
    let word = match why {
        Refusal::Receiver => {
            t!("Not sent: the provider does not know one of the addresses. Nobody got the mail.")
        }
        Refusal::Sender => t!("Not sent: the provider does not accept your address as the sender."),
        Refusal::Mail => t!("Not sent: the provider refused this mail."),
        Refusal::Later => {
            t!("Not sent: the provider takes no mail at the moment. Please try again later.")
        }
        Refusal::Net(Trouble::Rejected | Trouble::AppPassword | Trouble::Off) => {
            t!("Not sent: the server for sending does not accept the password.")
        }
        Refusal::Net(Trouble::Unsafe) => {
            t!("Not sent: no safe connection to the server for sending.")
        }
        Refusal::Net(_) => t!("Not sent: the server for sending cannot be reached."),
    };
    Some(word.into())
}
