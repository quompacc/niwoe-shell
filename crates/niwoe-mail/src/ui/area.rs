//! The strip at the left edge: mail, calendar, contacts, each with a column of its
//! own beside it.

use niwoe_i18n::t;
use niwoe_scene::kit::{capsule_fill, round_fill, side_ground, sign_in, state_fill, Rect};
use niwoe_tokens::Palette;
use niwoe_ui::effect::Symbol;
use tiny_skia::PixmapMut;

use super::app::{App, Target, M};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Area {
    #[default]
    Mail,
    Dates,
    People,
}

pub const AREAS: [Area; 3] = [Area::Mail, Area::Dates, Area::People];

impl Area {
    pub fn word(self) -> &'static str {
        match self {
            Area::Mail => t!("Mail"),
            Area::Dates => t!("Calendar"),
            Area::People => t!("Contacts"),
        }
    }

    fn sign(self) -> Symbol {
        match self {
            Area::Mail => Symbol::Mail,
            Area::Dates => Symbol::Calendar,
            Area::People => Symbol::User,
        }
    }
}

impl App {
    pub fn area_place(&self, i: usize) -> Rect {
        let side = M.rail_button as f32;
        let y = M.head as f32 + i as f32 * (side + M.line_gap as f32);
        Rect::new((M.rail as f32 - side) / 2.0, y, side, side)
    }

    pub fn area_at(&self, x: f64, y: f64) -> Option<Area> {
        let mut all = AREAS.into_iter().enumerate();
        let hit = all.find(|(i, _)| self.area_place(*i).contains(x, y));
        hit.map(|(_, area)| area)
    }

    /// What was open there still is.
    pub fn go_to(&mut self, area: Area) {
        match area {
            Area::Mail => self.area = Area::Mail,
            Area::Dates => self.open_dates(),
            Area::People => self.open_people(),
        }
        self.arrange();
    }
}

pub fn rail(out: &mut PixmapMut, app: &App, p: Palette) {
    let r = Rect::new(0.0, 0.0, M.rail as f32, app.height as f32);
    side_ground(out, p, r);
    for (i, area) in AREAS.into_iter().enumerate() {
        let (r, here) = (app.area_place(i), app.area == area);
        let touch = app.touch.on(Target::Area(area));
        if let Some(color) = state_fill(p, here, touch.0, touch.1) {
            round_fill(out, r, M.radius as f32, color);
        }
        let ink = if here { p.accent } else { p.text_dim };
        sign_in(out, area.sign(), ink, M.rail_icon, r);
        if area == Area::Mail && app.mails.unread() > 0 {
            let dot = M.dot as f32;
            let gap = M.line_gap as f32;
            let dot = Rect::new(r.right() - dot - gap, r.y + gap, dot, dot);
            capsule_fill(out, dot, p.accent);
        }
    }
}
