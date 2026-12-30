//! Where the parts of the card are that sets an account up.

use niwoe_i18n::t;
use niwoe_scene::draw::line_height;
use niwoe_scene::input::{button_width, wrap};
use niwoe_scene::kit::Rect;
use niwoe_tokens::Input;

use super::app::M;
use super::setup::{Draft, Part, Stage, KINDS};

const I: Input = Input::DEFAULT;

pub struct Places {
    pub title: Rect,
    pub about: Rect,
    /// Every part that can be pressed.
    pub parts: Vec<(Part, Rect)>,
    /// The servers, where they are only shown.
    pub servers: Rect,
    /// The names of the two servers, where they are written.
    pub heads: [Rect; 2],
    pub note: (Rect, Vec<String>),
    pub error: Rect,
}

/// The word on the button that goes on.
pub fn go_word(draft: &Draft) -> &'static str {
    match draft.stage {
        Stage::Address => t!("Next"),
        Stage::Searching => t!("Searching …"),
        Stage::Servers => t!("Connect"),
        Stage::Trying(_) => t!("Connecting …"),
    }
}

pub fn hand_word(draft: &Draft) -> &'static str {
    match draft.by_hand {
        true => t!("As found"),
        false => t!("By hand"),
    }
}

/// Whether there is a way back from the first card.
pub fn back_word(draft: &Draft, first: bool) -> Option<&'static str> {
    match draft.stage {
        Stage::Address if first => None,
        Stage::Address | Stage::Searching | Stage::Trying(_) => Some(t!("Cancel")),
        Stage::Servers => Some(t!("Back")),
    }
}

/// `first`: there is no account yet.
pub fn places(draft: &Draft, first: bool, width: i32, height: i32) -> Places {
    let f = |v: i32| v as f32;
    let (w, gap, small) = (f(M.card), f(M.gap), f(M.gap_small));
    let (caption, field, line) = (f(I.caption), f(I.field), line_height(M.text));
    let mut y = 0.0;
    let mut down = |h: f32, gap: f32| {
        let r = Rect::new(0.0, y, w, h);
        y += h + gap;
        r
    };
    let mut parts = Vec::new();
    let title = down(line_height(M.title), small);
    let about = down(line, gap);
    let (mut servers, mut heads) = (Rect::default(), [Rect::default(); 2]);
    let mut note = (Rect::default(), Vec::new());
    if draft.is_first() {
        down(caption, 0.0);
        parts.push((Part::Address, down(field, small)));
    } else {
        if draft.by_hand {
            for (kind, head) in KINDS.into_iter().zip(&mut heads) {
                *head = down(caption, 0.0);
                let r = down(field, small);
                let security = Rect {
                    x: r.right() - f(M.security),
                    w: f(M.security),
                    ..r
                };
                let port = Rect {
                    x: security.x - small - f(M.port),
                    w: f(M.port),
                    ..r
                };
                let host = Rect {
                    w: port.x - small,
                    ..r
                };
                let user = down(field, 2.0 * small);
                parts.extend([
                    (Part::Host(kind), host),
                    (Part::Port(kind), port),
                    (Part::Security(kind), security),
                    (Part::User(kind), user),
                ]);
            }
        } else {
            servers = down(2.0 * f(M.server), 2.0 * small);
        }
        let lines = wrap(&draft.note(), M.text, w);
        note = (down(lines.len() as f32 * line, 2.0 * small), lines);
        if !draft.browser() {
            down(caption, 0.0);
            parts.push((Part::Password, down(field, small)));
        }
    }
    let error = down(line, 2.0 * small);
    let row = down(f(I.button), 0.0);
    let go = button_width(go_word(draft));
    let go = Rect {
        x: row.right() - go,
        w: go,
        ..row
    };
    parts.push((Part::Go, go));
    if let Some(word) = back_word(draft, first) {
        let w = button_width(word);
        let x = go.x - small - w;
        parts.push((Part::Back, Rect { x, w, ..row }));
    }
    // Only where there is something to go back to.
    if !draft.is_first() && draft.found.is_some() {
        let w = button_width(hand_word(draft));
        parts.push((Part::ByHand, Rect { w, ..row }));
    }
    let left = ((f(width) - w) / 2.0).round();
    let top = ((f(height) - row.bottom()) / 2.0).round().max(f(M.pad));
    let to = |r: Rect| Rect {
        x: r.x + left,
        y: r.y + top,
        ..r
    };
    Places {
        title: to(title),
        about: to(about),
        parts: parts.into_iter().map(|(p, r)| (p, to(r))).collect(),
        servers: to(servers),
        heads: heads.map(to),
        note: (to(note.0), note.1),
        error: to(error),
    }
}
