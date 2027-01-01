//! The question in the middle of the window: what becomes of changes that
//! are not saved.

use niwoe_i18n::t;
use niwoe_scene::draw::line_height;
use niwoe_scene::kit::Rect;

use crate::app::M;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Cancel,
    Discard,
    Save,
    /// Write over what another program wrote.
    Over,
    /// Take what another program wrote.
    Reload,
}

#[derive(Debug, PartialEq)]
pub struct Card {
    pub title: String,
    text: &'static str,
    pub lines: Vec<String>,
    /// From left to right; the last one is what Enter does.
    pub buttons: Vec<(Answer, &'static str, Rect)>,
    pub on: usize,
    pub hover: Option<usize>,
    pub rect: Rect,
}

impl Card {
    fn new(title: String, text: &'static str, buttons: [(Answer, &'static str); 3]) -> Card {
        Card {
            title,
            text,
            lines: Vec::new(),
            buttons: buttons.map(|(a, s)| (a, s, Rect::default())).into(),
            on: 2,
            hover: None,
            rect: Rect::default(),
        }
    }

    pub fn unsaved(name: &str) -> Card {
        Card::new(
            t!("Save the changes to “{name}”?", name = name),
            "",
            [
                (Answer::Discard, t!("Don't save")),
                (Answer::Cancel, t!("Cancel")),
                (Answer::Save, t!("Save")),
            ],
        )
    }

    pub fn changed(name: &str) -> Card {
        let mut card = Card::new(
            t!("“{name}” has changed", name = name),
            t!("Another program has changed the file."),
            [
                (Answer::Reload, t!("Load again")),
                (Answer::Over, t!("Replace")),
                (Answer::Cancel, t!("Cancel")),
            ],
        );
        card.hover = None;
        card
    }

    pub fn arrange(&mut self, width: f32, height: f32) {
        let pad = M.card_pad as f32;
        let between = M.box_pad as f32 / 2.0;
        let wide = |label: &str| {
            niwoe_ui::measure_text(label, M.label).0 as f32 + 2.0 * M.bar_start as f32
        };
        let all: f32 = self.buttons.iter().map(|b| wide(b.1) + between).sum();
        let w = (M.card as f32)
            .max(all - between + 2.0 * pad)
            .min(width - 2.0 * M.margin as f32);
        let room = w - 2.0 * pad;
        self.lines = lines(self.text, room);
        let line = line_height(M.label);
        let button = M.card_button as f32;
        let text = self.lines.len() as f32 * line;
        let h = pad + line + M.item_gap as f32 + text + pad + button + pad;
        let r = Rect::new(
            ((width - w) / 2.0).round(),
            ((height - h) / 2.0).round().max(0.0),
            w,
            h,
        );
        self.rect = r;
        let mut x = r.right() - pad;
        for (_, label, rect) in self.buttons.iter_mut().rev() {
            let own = wide(label);
            *rect = Rect::new(x - own, r.bottom() - pad - button, own, button);
            x -= own + between;
        }
        // What throws something away stands apart, if there is room.
        let first = &mut self.buttons[0].2;
        first.x = first.x.min(r.x + pad);
    }

    pub fn at(&self, x: f64, y: f64) -> Option<usize> {
        self.buttons.iter().position(|b| b.2.contains(x, y))
    }
}

/// `text` broken into lines of at most `room` pixels.
pub fn lines(text: &str, room: f32) -> Vec<String> {
    let mut out = vec![String::new()];
    for word in text.split(' ') {
        let line = out.last().map_or("", String::as_str);
        let longer = match line {
            "" => word.to_owned(),
            _ => format!("{line} {word}"),
        };
        let fits = niwoe_ui::measure_text(&longer, M.label).0 as f32 <= room;
        match out.last_mut() {
            Some(last) if fits || last.is_empty() => *last = longer,
            _ => out.push(word.to_owned()),
        }
    }
    out
}
