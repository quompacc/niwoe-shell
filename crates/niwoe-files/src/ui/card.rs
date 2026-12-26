//! A card in the middle of the window: it asks for a name, a password, a
//! yes, or shows the facts of a file. While it is there, nothing else is.

use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use niwoe_i18n::t;
use niwoe_scene::draw::line_height;
use niwoe_scene::field::Field;
use niwoe_scene::kit::Rect;
use niwoe_tokens::Files;

const M: Files = Files::DEFAULT;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Button {
    Cancel,
    Skip,
    KeepBoth,
    /// What the card is for.
    #[default]
    Go,
}

/// A line to type in.
pub struct Input {
    pub label: &'static str,
    pub field: Field,
    /// Shown as dots.
    pub secret: bool,
    pub rect: Rect,
}

impl Input {
    pub fn new(label: &'static str, text: &str) -> Input {
        Input {
            label,
            field: Field::new(text),
            secret: false,
            rect: Rect::default(),
        }
    }

    pub fn secret(label: &'static str) -> Input {
        Input {
            secret: true,
            ..Input::new(label, "")
        }
    }

    pub fn text(&self) -> &str {
        &self.field.text
    }

    /// The field with dots for its characters, for drawing and clicking.
    pub fn shown(&self) -> std::borrow::Cow<'_, str> {
        match self.secret {
            true => "•".repeat(self.field.text.chars().count()).into(),
            false => self.field.text.as_str().into(),
        }
    }
}

/// So long a card that comes on its own takes no answer.
pub const GRACE: Duration = Duration::from_millis(400);

/// Whether a card is still there, for who works for it.
#[derive(Debug, Clone)]
pub struct Seen(Weak<()>);

impl Seen {
    pub fn gone(&self) -> bool {
        self.0.strong_count() == 0
    }
}

impl PartialEq for Seen {
    fn eq(&self, other: &Seen) -> bool {
        self.0.ptr_eq(&other.0)
    }
}

#[derive(Default)]
pub struct Card {
    pub title: String,
    /// What is to be said, broken into lines when it is laid out.
    pub text: String,
    pub lines: Vec<String>,
    pub facts: Vec<(&'static str, String)>,
    pub inputs: Vec<Input>,
    /// Which input has the keyboard.
    pub on: usize,
    /// One of several, side by side.
    pub picks: Vec<(&'static str, Rect)>,
    pub picked: usize,
    pub switches: Vec<(&'static str, bool, Rect)>,
    /// What is wrong with what was typed.
    pub problem: String,
    /// At work: it cannot be confirmed again.
    pub busy: bool,
    pub buttons: Vec<(Button, &'static str, Rect)>,
    /// The one Enter takes.
    pub enter: Button,
    /// It comes on its own, in the middle of other work: what was meant for
    /// the files must not answer it.
    pub sudden: bool,
    /// Since when it is the one in front.
    pub since: Option<Instant>,
    /// Who works for it looks whether it is still there.
    alive: Arc<()>,
    pub rect: Rect,
    /// Tops of the text, the facts and the problem.
    pub tops: [f32; 3],
}

impl Card {
    pub fn new(title: String, text: String, go: &'static str) -> Card {
        Card {
            title,
            text,
            buttons: vec![
                (Button::Cancel, t!("Cancel"), Rect::default()),
                (Button::Go, go, Rect::default()),
            ],
            ..Card::default()
        }
    }

    pub fn seen(&self) -> Seen {
        Seen(Arc::downgrade(&self.alive))
    }

    /// A card that only tells something.
    pub fn told(title: String, text: String) -> Card {
        let mut card = Card::new(title, text, "");
        card.buttons = vec![(Button::Go, t!("Close"), Rect::default())];
        card
    }

    /// Whether it was there long enough to be read. A key held down keeps
    /// it waiting.
    pub fn ready(&mut self) -> bool {
        let now = Instant::now();
        let since = *self.since.get_or_insert(now);
        let ready = !self.sudden || now.duration_since(since) >= GRACE;
        if !ready {
            self.since = Some(now);
        }
        ready
    }

    /// Lay it out in a window of this size.
    pub fn arrange(&mut self, width: f32, height: f32) {
        let f = |v: i32| v as f32;
        let (pad, gap) = (f(M.card_pad), f(M.card_gap));
        let wide = |label: &str| {
            let w = niwoe_ui::measure_text(label, M.text).0 as f32 + 2.0 * f(M.card_gap);
            w.max(f(M.card_button_min)).round()
        };
        // Four buttons with long words need a wider card.
        let row: f32 = self.buttons.iter().map(|b| wide(b.1) + f(M.tile_gap)).sum();
        let row = row - f(M.tile_gap) + 2.0 * pad;
        let w = f(M.card).max(row).min(width - 2.0 * f(M.pad));
        let inner = w - 2.0 * pad;
        self.lines = self
            .text
            .lines()
            .flat_map(|l| wrap(l, M.text, inner))
            .take(M.card_lines)
            .collect();
        let line = line_height(M.text);
        let x = ((width - w) / 2.0).round();
        let left = x + pad;
        // From the top of the card; moved to its place at the end.
        let mut y = pad + line;
        let mut tops = [0.0; 3];
        if !self.lines.is_empty() {
            y += gap / 2.0;
            tops[0] = y;
            y += line * self.lines.len() as f32;
        }
        if !self.facts.is_empty() {
            y += gap;
            tops[1] = y;
            y += f(M.list_head) * self.facts.len() as f32;
        }
        for input in &mut self.inputs {
            y += gap;
            if !input.label.is_empty() {
                y += line_height(M.small) + f(M.menu_pad);
            }
            input.rect = Rect::new(left, y, inner, f(M.card_button));
            y = input.rect.bottom();
        }
        if !self.picks.is_empty() {
            y += gap;
            let edge = f(M.segment_pad);
            let one = (inner - 2.0 * edge) / self.picks.len() as f32;
            for (i, (_, r)) in self.picks.iter_mut().enumerate() {
                let height = f(M.segment) - 2.0 * edge;
                *r = Rect::new(left + edge + i as f32 * one, y + edge, one, height);
            }
            y += f(M.segment);
        }
        if !self.switches.is_empty() {
            y += gap / 2.0;
        }
        for (_, _, r) in &mut self.switches {
            *r = Rect::new(left, y, inner, f(M.menu_row));
            y = r.bottom();
        }
        if !self.problem.is_empty() {
            y += gap / 2.0;
            tops[2] = y;
            y += line_height(M.small);
        }
        y += pad;
        let mut end = x + w - pad;
        for (_, label, r) in self.buttons.iter_mut().rev() {
            let wide = wide(label);
            *r = Rect::new(end - wide, y, wide, f(M.card_button));
            end = r.x - f(M.tile_gap);
        }
        let h = y + f(M.card_button) + pad;
        let top = ((height - h) / 2.0).max(0.0).round();
        self.rect = Rect::new(x, top, w, h);
        for t in &mut tops {
            *t += top;
        }
        self.tops = tops;
        let inputs = self.inputs.iter_mut().map(|i| &mut i.rect);
        let picks = self.picks.iter_mut().map(|(_, r)| r);
        let switches = self.switches.iter_mut().map(|(_, _, r)| r);
        let buttons = self.buttons.iter_mut().map(|(_, _, r)| r);
        for r in inputs.chain(picks).chain(switches).chain(buttons) {
            r.y += top;
        }
    }

    pub fn input(&mut self) -> Option<&mut Input> {
        self.inputs.get_mut(self.on)
    }

    pub fn typed(&self, i: usize) -> &str {
        self.inputs.get(i).map_or("", Input::text)
    }

    pub fn switched(&self, i: usize) -> bool {
        self.switches.get(i).is_some_and(|(_, on, _)| *on)
    }
}

/// `text` in lines of at most `room`; a word that is longer is cut.
pub fn wrap(text: &str, size: f32, room: f32) -> Vec<String> {
    let fits = |s: &str| niwoe_ui::measure_text(s, size).0 as f32 <= room;
    let mut out = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let before = line.len();
        if before > 0 {
            line.push(' ');
        }
        line.push_str(word);
        if before > 0 && !fits(&line) {
            line.truncate(before);
            out.push(std::mem::replace(&mut line, word.to_owned()));
        }
    }
    if !line.is_empty() {
        out.push(line);
    }
    for line in &mut out {
        if !fits(line) {
            *line = niwoe_ui::truncate_to_fit(line, room as i32, size).to_string();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_card_fits_the_smallest_window_and_nothing_lies_on_another() {
        let mut card = Card::new("Verbinden".into(), "Ein Satz dazu. ".repeat(9), "Verbinden");
        card.inputs = vec![Input::new("Server", "nas"), Input::secret("Passwort")];
        card.switches = vec![("Merken", true, Rect::default())];
        card.problem = "Falsch".into();
        card.arrange(M.min_width as f32, M.min_height as f32);
        assert!(card.rect.bottom() <= M.min_height as f32, "{:?}", card.rect);
        assert!(card.rect.x >= 0.0);
        let bottom = card.inputs[1].rect.bottom();
        assert!(card.switches[0].2.y >= bottom);
        assert!(card.buttons[0].2.y > card.switches[0].2.bottom());
        assert!(card.buttons[0].2.right() < card.buttons[1].2.x);
        assert!(card.lines.len() > 1);
        let none = Rect::default();
        card.buttons.insert(1, (Button::Skip, "Überspringen", none));
        card.buttons
            .insert(2, (Button::KeepBoth, "Beide behalten", none));
        card.arrange(M.min_width as f32, M.min_height as f32);
        assert!(card.buttons[0].2.x >= card.rect.x + M.card_pad as f32);
    }

    #[test]
    fn a_password_is_shown_as_dots() {
        let mut input = Input::secret("Passwort");
        input.field.insert("schön");
        assert_eq!(input.shown(), "•••••");
    }
}
