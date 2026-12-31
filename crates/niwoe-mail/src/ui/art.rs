//! The picture of a mail with a design: when it is asked for, and where its
//! links are.

use niwoe_i18n::t;
use niwoe_mail::clean::{Link, LinkWarning};
use niwoe_mail::web::{page, Colors, Drawing, Drawn, Order, MOST_WIDTH};
use niwoe_scene::kit::Rect;
use niwoe_tokens::Palette;
use niwoe_ui::Scale;

use super::app::M;
use super::mails::{Mails, Open};
use super::page::Page;

/// What a picture was made for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Key {
    mail: i64,
    width: u32,
    scale: Scale,
    colors: Colors,
}

/// The picture of the open mail.
#[derive(Default)]
pub struct Art {
    key: Option<Key>,
    /// The number of the one that is waited for.
    turn: Option<u32>,
    /// It stops when another mail is opened.
    drawing: Option<Drawing>,
    pub drawn: Option<(Drawn, Scale)>,
}

pub fn colors(p: Palette) -> Colors {
    let rgb = |c: niwoe_tokens::Color| [c.r, c.g, c.b];
    Colors {
        text: rgb(p.text),
        dim: rgb(p.text_dim),
        link: rgb(p.accent),
    }
}

pub fn link_word(warning: LinkWarning) -> &'static str {
    match warning {
        LinkWarning::TextShowsOtherDomain => t!("The text shows another address."),
        LinkWarning::IpAddressHost => t!("The address is only a number."),
        LinkWarning::LookalikeDomain => t!("The address only looks like a known one."),
        LinkWarning::EmbeddedCredentials => t!("The address begins with a false name."),
        LinkWarning::UnusualPort => t!("The address has an unusual port."),
    }
}

/// A mail with a design is made for a narrow page, often of a fixed width.
/// In a wider pane it grows along, up to this.
const MOST_GROWTH: f32 = 1.5;

fn growth(room: f32) -> f32 {
    (room / M.page_max as f32).clamp(1.0, MOST_GROWTH)
}

impl Mails {
    /// The picture the open mail needs, if it is not on its way or there.
    pub fn picture(&self, colors: Colors) -> Option<(Key, Order)> {
        let (Some(Open::Here(mail, page_)), Some(id)) = (&self.open, self.chosen) else {
            return None;
        };
        let web = mail.web.as_ref()?;
        let scale = niwoe_ui::scale::current();
        let key = Key {
            mail: id,
            width: scale.len(page_.room.max(1.0) as u32).min(MOST_WIDTH),
            scale,
            colors,
        };
        // While the window is drawn larger one at a time is enough.
        if self.art.turn.is_some() || self.art.key == Some(key) {
            return None;
        }
        let order = Order {
            html: page(web, colors, self::colors(Palette::LIGHT), M.text),
            width: key.width,
            zoom: scale.factor() * growth(page_.room),
        };
        Some((key, order))
    }

    pub fn asked(&mut self, key: Key, turn: u32, drawing: Option<Drawing>) {
        self.art.key = Some(key);
        self.art.turn = Some(turn);
        self.art.drawing = drawing;
    }

    /// It came, or cannot be drawn: then the mail shows as text.
    pub fn drew(&mut self, turn: u32, drawn: Option<Drawn>) {
        if self.art.turn != Some(turn) {
            return;
        }
        (self.art.turn, self.art.drawing) = (None, None);
        let (Some(Open::Here(mail, page)), Some(key)) = (&mut self.open, self.art.key) else {
            return;
        };
        match drawn {
            Some(drawn) => self.art.drawn = Some((drawn, key.scale)),
            None => {
                mail.web = None;
                mail.undrawn = true;
                self.marked = None;
            }
        }
        *page = Page::new(mail, page.width, self.art.drawn.as_ref());
    }

    /// The link under this point of the window.
    pub fn link_at(&self, x: f64, y: f64, pane: Rect) -> Option<usize> {
        if let Some(link) = self.text_link_at(x, y, pane) {
            return Some(link);
        }
        let (Some(Open::Here(_, page)), Some((drawn, scale))) = (&self.open, &self.art.drawn)
        else {
            return None;
        };
        let top = page.web.filter(|_| pane.contains(x, y))?;
        let x = (x as f32 - pane.x - M.pad as f32) * scale.factor();
        let y = (y as f32 - pane.y - top + self.read.0) * scale.factor();
        let on = |[l, t, w, h]: [f32; 4]| x >= l && x < l + w && y >= t && y < t + h;
        // What was drawn last lies on top.
        let hit = drawn.links.iter().rev().find(|(place, _)| on(*place));
        hit.map(|(_, number)| *number)
            .filter(|n| self.link(*n).is_some())
    }

    pub fn link(&self, number: usize) -> Option<&Link> {
        match &self.open {
            Some(Open::Here(mail, _)) => match &mail.web {
                Some(web) => web.links.get(number),
                None => mail.links.get(number).map(|(_, link)| link),
            },
            _ => None,
        }
    }
}
