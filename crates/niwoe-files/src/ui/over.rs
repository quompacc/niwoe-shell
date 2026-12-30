//! What lies over the files: the menu of the right button, the card that
//! asks, and at the lower right how far the tasks are.

use niwoe_i18n::t;
use niwoe_scene::draw::{line_height, symbol, text};
use niwoe_scene::field::Field;
use niwoe_scene::kit::{
    button_ground, focus_ring, raised, rim, round_fill, state_fill, switch, text_fit, Rect,
};
use niwoe_scene::Style;
use niwoe_tokens::{FileDialog, Palette};
use niwoe_ui::effect::Symbol;
use tiny_skia::PixmapMut;

use super::app::App;
use super::card::{Button, Card};
use super::context::{Context, Do, Line};
use super::layout::Target;
use super::render::{field, right, touched, M};
use crate::ops::written;
use niwoe_scene::input::top_in;

/// Tasks shown one over the other.
const SHOWN: usize = 3;

pub fn over(out: &mut PixmapMut, app: &App, style: &Style) {
    tasks(out, app, style);
    if let Some(context) = &app.work.context {
        menu(out, app, context, style);
        if let Some(programs) = &context.programs {
            menu(out, app, programs, style);
        }
    }
    if let Some((open, _)) = app.work.cards.front() {
        let all = Rect::new(0.0, 0.0, app.layout.width, app.layout.height);
        round_fill(out, all, 0.0, FileDialog::veil(style.palette));
        card(out, app, open, style);
    }
}

// ---- the menu ----

fn menu(out: &mut PixmapMut, app: &App, context: &Context, style: &Style) {
    let p = style.palette;
    raised(out, context.rect, style);
    let pad = M.place_pad as f32;
    for line in &context.lines {
        match line {
            Line::Rule(r) => round_fill(out, *r, 0.0, FileDialog::selected(p)),
            Line::Entry {
                what,
                sign,
                label,
                key,
                rect: r,
            } => {
                let (hover, pressed) = touched(app, Target::Entry(*what));
                let open = *what == Do::With && context.programs.is_some();
                if let Some(color) = state_fill(p, open, hover, pressed) {
                    round_fill(out, *r, M.radius as f32, color);
                }
                symbol(out, *sign, p.text_dim, M.icon, r.x + pad, r.middle());
                let x = r.x + 2.0 * pad + M.icon as f32;
                let mut end = r.right() - pad;
                if *what == Do::With {
                    end -= M.icon as f32;
                    let sign = Symbol::ChevronRight;
                    symbol(out, sign, p.text_dim, M.icon, end, r.middle());
                } else if !key.is_empty() {
                    right(out, key, end, *r, p.text_dim);
                    end -= niwoe_ui::measure_text(key, M.small).0 as f32 + pad;
                }
                text_fit(out, label, M.text, x, top_in(*r, M.text), end - x, p.text);
            }
        }
    }
}

// ---- the card ----

pub fn card_at(card: &Card, x: f64, y: f64) -> Target {
    let on = |r: &Rect| r.contains(x, y);
    if let Some((button, _, _)) = card.buttons.iter().find(|b| on(&b.2)) {
        return Target::Button(*button);
    }
    if let Some(i) = card.inputs.iter().position(|i| on(&i.rect)) {
        return Target::Input(i);
    }
    if let Some(i) = card.picks.iter().position(|p| on(&p.1)) {
        return Target::Pick(i);
    }
    if let Some(i) = card.switches.iter().position(|s| on(&s.2)) {
        return Target::Switch(i);
    }
    Target::Card
}

fn card(out: &mut PixmapMut, app: &App, card: &Card, style: &Style) {
    let p = style.palette;
    let r = card.rect;
    raised(out, r, style);
    let pad = M.card_pad as f32;
    let (x, room) = (r.x + pad, r.w - 2.0 * pad);
    let (ascent, _) = niwoe_ui::ui_line_metrics(M.text);
    let title = niwoe_ui::truncate_to_fit(&card.title, room as i32, M.text);
    let baseline = (r.y + pad + ascent).round() as i32;
    niwoe_ui::paint_strong(out, &title, x.round() as i32, baseline, M.text, p.text);

    let line = line_height(M.text);
    for (i, s) in card.lines.iter().enumerate() {
        text(
            out,
            s,
            M.text,
            x,
            card.tops[0] + i as f32 * line,
            p.text_dim,
        );
    }
    for (i, (label, value)) in card.facts.iter().enumerate() {
        let h = M.list_head as f32;
        let row = Rect::new(x, card.tops[1] + i as f32 * h, room, h);
        round_fill(
            out,
            Rect::new(row.x, row.y, row.w, 1.0),
            0.0,
            FileDialog::selected(p),
        );
        text(out, label, M.small, x, top_in(row, M.small), p.text_dim);
        let used = niwoe_ui::measure_text(label, M.small).0 as f32 + pad;
        let wide = niwoe_ui::measure_text(value, M.small).0 as f32;
        let start = x + (room - wide).max(used);
        let left = x + room - start;
        text_fit(
            out,
            value,
            M.small,
            start,
            top_in(row, M.small),
            left,
            p.text,
        );
    }
    for (i, input) in card.inputs.iter().enumerate() {
        let r = input.rect;
        if !input.label.is_empty() {
            let top = r.y - M.menu_pad as f32 - line_height(M.small);
            text(out, input.label, M.small, r.x, top, p.text_dim);
        }
        let on = i == card.on;
        if input.secret {
            let shown = input.shown();
            let mut dots = Field::new(&shown);
            if input.field.anchor != input.field.caret {
                dots.select_all();
            }
            field(out, p, &dots, "", r, on, false);
        } else {
            field(out, p, &input.field, "", r, on, false);
        }
    }
    picks(out, app, card, p);
    for (i, (label, on, r)) in card.switches.iter().enumerate() {
        if let Some(color) = state_fill(p, false, touched(app, Target::Switch(i)).0, false) {
            round_fill(out, *r, M.radius as f32, color);
        }
        text(out, label, M.text, r.x, top_in(*r, M.text), p.text);
        let x = r.right() - FileDialog::DEFAULT.toggle_width as f32;
        switch(out, p, x, r.middle(), *on);
    }
    if !card.problem.is_empty() {
        text_fit(out, &card.problem, M.small, x, card.tops[2], room, p.error);
    }
    for (button, label, r) in &card.buttons {
        let touch = touched(app, Target::Button(*button));
        let radius = M.radius as f32;
        button_ground(out, p, *r, radius, touch);
        let ink = if card.busy && *button != Button::Cancel {
            p.text_disabled()
        } else {
            p.text
        };
        // Enter takes this one.
        if *button == card.enter && card.buttons.len() > 1 {
            focus_ring(out, p, *r, radius);
        }
        let top = top_in(*r, M.text);
        niwoe_scene::draw::text_centered(out, label, M.text, r.x + r.w / 2.0, top, ink);
    }
}

fn picks(out: &mut PixmapMut, app: &App, card: &Card, p: Palette) {
    let (Some((_, a)), Some((_, b))) = (card.picks.first(), card.picks.last()) else {
        return;
    };
    let radius = M.radius as f32;
    let edge = M.segment_pad as f32;
    let groove = Rect::new(
        a.x - edge,
        a.y - edge,
        b.right() - a.x + 2.0 * edge,
        a.h + 2.0 * edge,
    );
    round_fill(out, groove, radius, p.control().groove);
    for (i, (label, r)) in card.picks.iter().enumerate() {
        let set = i == card.picked;
        let touch = touched(app, Target::Pick(i));
        if set {
            let skin = p.control();
            round_fill(out, *r, radius, skin.rest);
            rim(out, *r, radius, skin.rim);
        } else if let Some(color) = state_fill(p, false, touch.0, touch.1) {
            round_fill(out, *r, radius, color);
        }
        let ink = if set || touch.0 { p.text } else { p.text_dim };
        let top = top_in(*r, M.text);
        niwoe_scene::draw::text_centered(out, label, M.text, r.x + r.w / 2.0, top, ink);
    }
}

// ---- the tasks ----

impl App {
    /// The cards of the tasks, the oldest at the bottom, or the one that
    /// says what was done.
    fn task_cards(&self) -> Vec<Rect> {
        let f = |v: i32| v as f32;
        let running = self.work.jobs.iter().filter(|j| j.shown).count();
        let lines = line_height(M.text) + line_height(M.small);
        let (count, h) = match (running, self.work.told) {
            (0, None) => return Vec::new(),
            (0, Some(_)) => (1, f(M.card_button + 2 * M.tile_pad)),
            (n, _) => {
                let bar = f(M.task_bar) + f(M.tile_gap);
                (n.min(SHOWN), (lines + bar + 2.0 * f(M.card_gap)).round())
            }
        };
        let w = f(M.task).min(self.layout.width - 2.0 * f(M.pad));
        let x = self.layout.width - f(M.pad) - w;
        (0..count)
            .map(|i| {
                let up = (i + 1) as f32 * h + i as f32 * f(M.tile_gap);
                Rect::new(x, self.layout.height - f(M.pad) - up, w, h)
            })
            .collect()
    }

    pub fn task_at(&self, x: f64, y: f64) -> Option<Target> {
        let cards = self.task_cards();
        let i = cards.iter().position(|r| r.contains(x, y))?;
        let running = self.work.jobs.iter().any(|j| j.shown);
        Some(match running {
            true if stop_of(cards[i]).contains(x, y) => Target::Stop(i),
            false if !self.work.plain && back_of(cards[i]).contains(x, y) => Target::TakeBack,
            _ => Target::Task,
        })
    }
}

fn stop_of(card: Rect) -> Rect {
    let size = M.button as f32;
    let edge = M.tile_pad as f32 / 2.0;
    Rect::new(card.right() - size - edge, card.y + edge, size, size)
}

fn back_of(card: Rect) -> Rect {
    let w = niwoe_ui::measure_text(t!("Undo##files"), M.text).0 as f32 + 2.0 * M.card_gap as f32;
    let pad = M.tile_pad as f32;
    Rect::new(
        card.right() - pad - w,
        card.y + pad,
        w,
        M.card_button as f32,
    )
}

fn tasks(out: &mut PixmapMut, app: &App, style: &Style) {
    let p = style.palette;
    let cards = app.task_cards();
    let pad = M.card_gap as f32;
    let running: Vec<_> = app.work.jobs.iter().filter(|j| j.shown).collect();
    if running.is_empty() {
        if let (Some(r), Some(told)) = (cards.first(), app.work.told) {
            raised(out, *r, style);
            let x = r.x + pad;
            symbol(out, Symbol::Check, p.success, M.icon, x, r.middle());
            let x = x + M.icon as f32 + M.place_pad as f32;
            text(out, told, M.text, x, top_in(*r, M.text), p.text);
            if app.work.plain {
                return;
            }
            let back = back_of(*r);
            let touch = touched(app, Target::TakeBack);
            button_ground(out, p, back, M.radius as f32, touch);
            let (cx, top) = (back.x + back.w / 2.0, top_in(back, M.text));
            niwoe_scene::draw::text_centered(out, t!("Undo##files"), M.text, cx, top, p.text);
        }
        return;
    }
    for (i, (r, job)) in cards.iter().zip(running).enumerate() {
        raised(out, *r, style);
        let stop = stop_of(*r);
        let (hover, pressed) = touched(app, Target::Stop(i));
        if let Some(color) = state_fill(p, false, hover, pressed) {
            round_fill(out, stop, M.radius as f32, color);
        }
        let at = stop.x + (stop.w - M.icon as f32) / 2.0;
        symbol(out, Symbol::Close, p.text_dim, M.icon, at, stop.middle());
        let (x, room) = (r.x + pad, r.w - 2.0 * pad);
        let mut y = r.y + pad;
        let title = match job.progress.name.is_empty() {
            true => job.title.to_owned(),
            false => format!("{}: {}", job.title, job.progress.name),
        };
        text_fit(out, &title, M.text, x, y, stop.x - x, p.text);
        y += line_height(M.text);
        let below = match written(&job.progress) {
            s if s.is_empty() => t!("Under way …").to_owned(),
            s => s,
        };
        text_fit(out, &below, M.small, x, y, room, p.text_dim);
        y += line_height(M.small) + M.tile_gap as f32;
        let bar = Rect::new(x, y, room, M.task_bar as f32);
        round_fill(out, bar, bar.h / 2.0, p.control().groove);
        if job.progress.total > 0 {
            let part = job.progress.done as f32 / job.progress.total as f32;
            let done = Rect::new(x, y, (room * part.min(1.0)).max(bar.h), bar.h);
            round_fill(out, done, bar.h / 2.0, p.accent);
        }
    }
}
