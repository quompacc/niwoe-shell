//! The open mail, broken into lines: what stands where.

use std::ops::Range;

use niwoe_i18n::t;
use niwoe_mail::clean::SenderWarning;
use niwoe_mail::desk::Reading;
use niwoe_mail::web::Drawn;
use niwoe_scene::draw::line_height;
use niwoe_scene::format;
use niwoe_scene::input::{button_width, lines, wrap};
use niwoe_scene::kit::Rect;

use super::app::M;
use niwoe_tokens::Input;
use niwoe_ui::Scale;

/// How a line of the page looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Subject,
    Sender,
    /// Beside or below something, less important.
    Dim,
    Warning,
    /// The file of the mail with this place among them.
    Attachment(usize),
    /// The button that loads the pictures.
    Load,
    /// The button that changes between text and design.
    Turn,
    Text,
    /// Of the mail this one answers.
    Quoted,
}

pub struct Piece {
    pub look: Look,
    pub at: Rect,
    pub text: String,
    /// Where it is in the text of the mail, for the lines of that.
    pub range: Range<usize>,
}

pub struct Page {
    /// Of the pane it was made for.
    pub width: f32,
    /// Letters are not equally wide at every scale.
    pub scale: Scale,
    pub height: f32,
    pub pieces: Vec<Piece>,
    /// How wide its lines are. A design has the whole pane, as in a browser.
    pub room: f32,
    /// Where the picture of a mail with a design begins.
    pub web: Option<f32>,
    /// The line between the head and the text.
    pub edge: f32,
}

/// The letters of a subject are heavier and wider than those measured.
const HEAVY: f32 = 1.08;

pub fn warning_word(warning: SenderWarning) -> &'static str {
    match warning {
        SenderWarning::NameShowsOtherAddress => {
            t!("The name shows another address than the one it comes from.")
        }
        SenderWarning::ReplyToElsewhere => t!("Answers would go to another provider."),
        SenderWarning::Ambiguous => t!("It is not clear who sent this mail."),
        SenderWarning::LookalikeDomain => {
            t!("The address only looks like a known one.")
        }
    }
}

impl Page {
    /// `drawn`: the picture, at the scale it was made for.
    pub fn new(mail: &Reading, width: f32, drawn: Option<&(Drawn, Scale)>) -> Page {
        let pad = M.pad as f32;
        let whole = width - 2.0 * pad;
        let room = whole.min(M.page_max as f32);
        let (gap, small) = (M.gap as f32, M.gap_small as f32);
        let mut pieces = Vec::new();
        let mut y = 0.0;
        let mut put = |y: f32, look, h: f32, text: String| {
            let at = Rect::new(pad, y, room, h);
            pieces.push(Piece {
                look,
                at,
                text,
                range: 0..0,
            });
        };
        let subject = match mail.subject.is_empty() {
            true => t!("(no subject)"),
            false => &mail.subject,
        };
        let h = line_height(M.title);
        for line in wrap(subject, M.title * HEAVY, room) {
            put(y, Look::Subject, h, line);
            y += h;
        }
        y += small;

        let between = M.line_gap as f32 / 2.0;
        let (h, low) = (line_height(M.text), line_height(M.small));
        let (name, address) = &mail.from;
        let name = if name.is_empty() { address } else { name };
        put(y, Look::Sender, h, name.clone());
        y += h + between;
        if name != address {
            put(y, Look::Dim, low, address.clone());
            y += low + between;
        }
        if !mail.to.is_empty() {
            put(y, Look::Dim, low, t!("To: {names}", names = mail.to));
            y += low + between;
        }
        let when = format::moment(format::local(mail.date), format::now());
        put(y, Look::Dim, low, when);
        y += low + gap;

        let forged = t!("The provider says this mail does not come from there.");
        let warnings = mail.warnings.iter().map(|w| warning_word(*w));
        let sign = M.icon as f32 + M.row_pad as f32;
        for text in mail.forged.then_some(forged).into_iter().chain(warnings) {
            for (i, line) in wrap(text, M.text, room - sign).into_iter().enumerate() {
                let look = if i == 0 { Look::Warning } else { Look::Dim };
                let mut at = Rect::new(pad, y, room, h);
                if i > 0 {
                    at.x += sign;
                }
                pieces.push(Piece {
                    look,
                    at,
                    text: line,
                    range: 0..0,
                });
                y += h;
            }
            y += small;
        }
        for (i, part) in mail.attachments.iter().enumerate() {
            let name = match part.name.is_empty() {
                true => t!("Without a name"),
                false => &part.name,
            };
            let text = name.to_owned();
            // What is lit under the pointer stands out on both sides.
            let at = Rect::new(pad - small, y, room + 2.0 * small, M.row as f32);
            pieces.push(Piece {
                look: Look::Attachment(i),
                at,
                text,
                range: 0..0,
            });
            y += M.row as f32;
        }
        if !mail.attachments.is_empty() {
            y += small;
        }
        let remote = mail.web.as_ref().is_some_and(|web| !web.remote.is_empty());
        let notes = [
            (
                remote && !mail.loaded,
                t!("The sender sees that you read this mail when you load them."),
            ),
            (
                remote && mail.loaded,
                t!("Some pictures could not be loaded."),
            ),
            (
                mail.undrawn,
                t!("This mail could not be drawn. Here is its text."),
            ),
        ];
        for (_, note) in notes.into_iter().filter(|n| n.0) {
            let at = Rect::new(pad, y, room, low);
            let (look, text) = (Look::Dim, note.to_owned());
            pieces.push(Piece {
                look,
                at,
                text,
                range: 0..0,
            });
            y += low + small;
        }
        let turn = match (&mail.web, &mail.design) {
            (Some(_), _) => Some((Look::Turn, t!("Show as text"))),
            (None, Some(_)) => Some((Look::Turn, t!("Show with its design"))),
            (None, None) => None,
        };
        let load = (remote && !mail.loaded).then_some((Look::Load, t!("Load pictures")));
        let mut x = pad;
        for (look, text) in turn.into_iter().chain(load) {
            let text = text.to_owned();
            let at = Rect::new(x, y, button_width(&text), Input::DEFAULT.button as f32);
            x = at.right() + small;
            pieces.push(Piece {
                look,
                at,
                text,
                range: 0..0,
            });
        }
        if x > pad {
            y += Input::DEFAULT.button as f32 + small;
        }
        // As much room above the line as between two parts of the head.
        let more = mail.forged || !mail.warnings.is_empty() || !mail.attachments.is_empty();
        if more || x > pad || remote || mail.undrawn {
            y += small;
        }
        let edge = y;
        y += gap;

        let step = (h + M.line_gap as f32).round();
        let web = mail.web.as_ref().map(|_| y);
        if let (Some(_), Some((drawn, scale))) = (web, drawn) {
            y += drawn.picture.height() as f32 / scale.factor() + M.gap_small as f32;
        }
        let written = if web.is_some() { "" } else { &mail.text };
        for part in lines(written, M.text, room) {
            let text = mail.text[part.clone()].trim_end();
            let range = part.start..part.start + text.len();
            // Broken lines of a quote do not begin with its sign again.
            let from = mail.text[..part.start].rfind('\n').map_or(0, |i| i + 1);
            let look = match mail.text[from..].trim_start().starts_with('>') {
                true => Look::Quoted,
                false => Look::Text,
            };
            if !text.is_empty() {
                let at = Rect::new(pad, y, room, h);
                let text = text.to_owned();
                pieces.push(Piece {
                    look,
                    at,
                    text,
                    range,
                });
            }
            y += step;
        }
        let cut = match (web, drawn) {
            (Some(_), drawn) => drawn.is_some_and(|(d, _)| d.cut),
            _ => mail.cut,
        };
        let empty = web.is_none() && mail.text.is_empty();
        let end = match (cut, empty) {
            (true, _) => Some(t!("This mail goes on, but is too long to show.")),
            (false, true) => Some(t!("This mail has no text.")),
            _ => None,
        };
        if let Some(end) = end {
            let at = Rect::new(pad, y, room, h);
            let text = end.to_owned();
            let look = Look::Dim;
            pieces.push(Piece {
                look,
                at,
                text,
                range: 0..0,
            });
            y += step;
        }
        Page {
            width,
            scale: niwoe_ui::scale::current(),
            height: y + pad,
            room: if web.is_some() { whole } else { room },
            web,
            pieces,
            edge,
        }
    }

    /// Where a button is: `Look::Load` or `Look::Turn`.
    pub fn button(&self, look: Look) -> Option<Rect> {
        let mut all = self.pieces.iter();
        all.find(|p| p.look == look).map(|p| p.at)
    }

    /// The file at this height and width of the page, and whether at its
    /// button to keep it.
    pub fn file_at(&self, x: f32, y: f32) -> Option<(usize, bool)> {
        self.pieces.iter().find_map(|piece| match piece.look {
            Look::Attachment(i) if piece.at.contains(x.into(), y.into()) => {
                Some((i, keep_place(piece.at).contains(x.into(), y.into())))
            }
            _ => None,
        })
    }
}

/// The button to keep a file, at the end of its row.
pub fn keep_place(row: Rect) -> Rect {
    Rect::new(row.right() - row.h, row.y, row.h, row.h)
}
