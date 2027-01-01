//! The appointment that is written down, in the window: where its page is,
//! what its buttons do, and what becomes of it at the provider.

use niwoe_i18n::t;
use niwoe_mail::cal::change::{Every, Job};
use niwoe_mail::cal::write::NotDone;
use niwoe_mail::cal::Happening;
use niwoe_scene::draw::line_height;
use niwoe_scene::input::button_width;
use niwoe_scene::keys::{Key, Mods};
use niwoe_scene::kit::Rect;
use niwoe_scene::menu::item;
use niwoe_tokens::Input;
use niwoe_ui::effect::Symbol;

use super::app::{Action, App, M};
use super::area::Area;
use super::dates::{first, When};
use super::mails::Want;
use super::plan::{buttons, Bit, Planning};
use super::plan_words::{every_word, not_done};
use super::tools::Do;
use super::typing::Wish;

/// What a choice offers, in its order.
const OFTEN: [Option<Every>; 5] = [
    None,
    Some(Every::Day),
    Some(Every::Week),
    Some(Every::Month),
    Some(Every::Year),
];

impl App {
    /// The page shows.
    pub fn plans(&self) -> bool {
        self.area == Area::Dates && !self.links.on && self.dates.form.is_some()
    }

    pub fn can_plan(&self) -> bool {
        self.dates.calendars.iter().any(|c| c.writable)
    }

    /// Whether this one can be changed here, or why not.
    pub fn is_fixed(&self, h: &Happening) -> Option<&'static str> {
        let calendar = self.dates.calendar(h.calendar);
        match (calendar.is_some_and(|c| c.writable), h.guests) {
            (false, _) => Some(t!("This calendar is for reading only.")),
            (true, true) => Some(t!(
                "Others are invited: so far this can only be changed in another program."
            )),
            (true, false) => None,
        }
    }

    // ---- where it is ----

    /// The page below its title, and above its buttons.
    pub fn plan_area(&self) -> Rect {
        let Some(page) = self.sheet().day else {
            return Rect::default();
        };
        let y = page.y + line_height(M.text) + (M.gap_small + M.gap) as f32;
        let end = buttons(page)[0].1.y - M.gap as f32;
        Rect::new(page.x, y, page.w, end - y)
    }

    pub fn plan_buttons(&self) -> [(Bit, Rect); 2] {
        buttons(self.sheet().day.unwrap_or_default())
    }

    /// `None` beside the page.
    pub fn plan_at(&self, x: f64, y: f64) -> Option<Option<Bit>> {
        let form = self.dates.form.as_ref().filter(|_| self.plans())?;
        if !self.sheet().day?.contains(x, y) {
            return None;
        }
        let mut two = self.plan_buttons().into_iter();
        if let Some((bit, _)) = two.find(|(_, r)| r.contains(x, y)) {
            return Some(Some(bit));
        }
        let area = self.plan_area();
        if !area.contains(x, y) {
            return Some(None);
        }
        let (x, y) = (x - f64::from(area.x), y - f64::from(area.y));
        let y = y + f64::from(form.scroll.0);
        let hit = form.places.iter().find(|(_, r)| r.contains(x, y));
        Some(hit.map(|(bit, _)| *bit).filter(|bit| form.is_free(*bit)))
    }

    /// The buttons at the foot of an open appointment, from its left edge.
    pub fn entry_tools(&self, h: &Happening) -> Vec<(When, &'static str, Rect)> {
        if self.is_fixed(h).is_some() {
            return Vec::new();
        }
        let mut x = 0.0;
        let place = |(what, word)| {
            let w = button_width(word);
            let r = Rect::new(x, 0.0, w, Input::DEFAULT.button as f32);
            x += w + M.gap_small as f32;
            (what, word, r)
        };
        let two = [(When::Change, t!("Change")), (When::Delete, t!("Delete"))];
        two.into_iter().map(place).collect()
    }

    pub fn arrange_plan(&mut self) {
        let area = self.plan_area();
        if let Some(form) = &mut self.dates.form {
            form.arrange(area);
        }
    }

    // ---- what is done ----

    /// A new one, on the day that is chosen.
    pub fn plan_new(&mut self) {
        if self.dates.form.is_some() {
            return self.links.on = false;
        }
        let known = |id: &i64| self.dates.calendar(*id).is_some_and(|c| c.writable);
        let all = self.dates.calendars.iter().filter(|c| c.writable);
        let shown = all.clone().find(|c| c.shown).map(|c| c.id);
        let calendar = self.dates.last.filter(known).or(shown);
        let Some(calendar) = calendar.or(all.map(|c| c.id).next()) else {
            return;
        };
        let name = match niwoe_mail::token::token() {
            Ok(name) => name,
            Err(e) => return tracing::warn!("name of an appointment: {e}"),
        };
        (self.links.on, self.dates.open) = (false, None);
        let (day, now) = (self.dates.day, self.dates.now);
        self.dates.form = Some(Planning::new(name, calendar, day, now));
        self.arrange();
    }

    fn opened(&self) -> Option<Happening> {
        let key = self.dates.open?;
        let mut all = self.dates.all.iter();
        all.find(|h| (h.event, h.start) == key).cloned()
    }

    pub fn plan_change(&mut self) {
        let open = self.opened().filter(|h| self.is_fixed(h).is_none());
        if let (Some(h), None) = (open, &self.dates.going) {
            self.dates.form = Some(Planning::change(&h));
        }
    }

    /// Asks once more, in place; of a series whether all of it.
    pub fn plan_delete(&mut self, at: (f32, f32)) {
        let open = self.opened().filter(|h| self.is_fixed(h).is_none());
        let (Some(h), None) = (open, &self.dates.going) else {
            return;
        };
        let all = |word: &str| item(Do::DropDate(false), Symbol::Trash, word);
        let items = match h.repeats {
            false => vec![all(t!("Really delete?"))],
            true => vec![
                item(
                    Do::DropDate(true),
                    Symbol::Trash,
                    t!("Delete only this one"),
                ),
                all(t!("Delete the whole series")),
            ],
        };
        self.offer(0, items, at);
    }

    pub fn drop_date(&mut self, only: bool) {
        self.doing = None;
        let Some(h) = self.opened() else { return };
        let only = only.then_some(h.start);
        let event = h.event;
        self.dates.going = Some(self.hand_over(Job::Delete { event, only }));
    }

    fn hand_over(&mut self, job: Job) -> u64 {
        self.dates.jobs += 1;
        self.mails.wants.push(Want::Write(self.dates.jobs, job));
        self.dates.jobs
    }

    /// Something is on its way to the provider.
    pub fn writes_dates(&self) -> bool {
        let sends = self.dates.form.as_ref().is_some_and(|f| f.sends.is_some());
        sends || self.dates.going.is_some()
    }

    pub fn use_bit(&mut self, bit: Bit) {
        let area = self.plan_area();
        let Some(form) = &mut self.dates.form else {
            return;
        };
        let place = form.places.iter().find(|(b, _)| *b == bit);
        let below = place.map_or((0.0, 0.0), |(_, r)| {
            (area.x + r.x, area.y + r.bottom() - form.scroll.0)
        });
        match bit {
            Bit::WholeDay if form.is_free(bit) => form.turn_whole_day(),
            Bit::Every if form.is_free(bit) => {
                let one = |every| item(Do::Every(every), Symbol::Refresh, every_word(every));
                self.offer(0, OFTEN.map(one).into(), below);
            }
            Bit::Calendar if form.is_free(bit) => {
                let all = self.dates.calendars.iter().filter(|c| c.writable);
                let one = |c: &niwoe_mail::cal::Calendar| {
                    item(Do::Into(c.id), Symbol::Calendar, c.name.clone())
                };
                self.offer(0, all.map(one).collect(), below);
            }
            Bit::Save => self.keep_plan(),
            Bit::Cancel => self.leave_plan(),
            _ => {}
        }
    }

    pub fn choose_every(&mut self, every: Option<Every>) {
        self.doing = None;
        if let Some(form) = &mut self.dates.form {
            form.every = every;
            form.changed();
        }
    }

    pub fn choose_calendar(&mut self, id: i64) {
        self.doing = None;
        if let Some(form) = &mut self.dates.form {
            form.calendar = id;
            form.changed();
        }
    }

    fn keep_plan(&mut self) {
        let Some(form) = self.dates.form.as_mut().filter(|f| f.sends.is_none()) else {
            return;
        };
        match form.job() {
            Some(job) => {
                let number = self.hand_over(job);
                if let Some(form) = &mut self.dates.form {
                    form.sends = Some(number);
                }
            }
            // Nothing is another than before.
            None if form.is_fine() => self.dates.form = None,
            None => {}
        }
    }

    /// What was typed does not go without a second click.
    fn leave_plan(&mut self) {
        let Some(form) = &self.dates.form else { return };
        if form.sends.is_some() {
            return;
        }
        if !form.touched {
            return self.drop_plan();
        }
        let sure = item(Do::DropPlan, Symbol::Trash, t!("Discard what was typed"));
        let r = self.plan_buttons()[0].1;
        self.offer(0, vec![sure], (r.x, r.y));
    }

    pub fn drop_plan(&mut self) {
        (self.doing, self.dates.form) = (None, None);
    }

    /// What the provider said.
    pub fn written(&mut self, job: u64, done: Result<(), NotDone>) {
        if self.dates.going.take_if(|going| *going == job).is_some() {
            match done {
                Ok(()) => self.dates.open = None,
                Err(why) => self.dates.said = Some(not_done(why)),
            }
            return;
        }
        let form = self.dates.form.as_mut();
        let Some(form) = form.filter(|f| f.sends == Some(job)) else {
            return;
        };
        if let Err(why) = done {
            return form.failed(why);
        }
        let (plan, event) = (form.plan(), form.event());
        if form.is_new() {
            self.dates.last = Some(form.calendar);
        }
        self.dates.form = None;
        let day = plan.start.date();
        self.turn_to(day);
        self.dates.small = first(day);
        self.dates.open = event.map(|event| (event, plan.start));
    }

    /// The pointer went down on a field, or goes on with the button held.
    pub fn point_plan(&mut self, bit: Bit, x: f64, y: f64, extend: bool) {
        let area = self.plan_area();
        if let Some(form) = &mut self.dates.form {
            form.click(bit, x as f32 - area.x, y as f32 - area.y, extend);
            if extend {
                form.show_caret(area);
            }
        }
    }

    pub fn plan_pasted(&mut self, text: &str) {
        let area = self.plan_area();
        if let Some(form) = &mut self.dates.form {
            form.pasted(text);
            form.arrange(area);
            form.show_caret(area);
        }
    }

    pub fn plan_key(&mut self, key: Key, mods: Mods, text: &str) -> Action {
        let area = self.plan_area();
        let Some(form) = &mut self.dates.form else {
            return Action::None;
        };
        match form.key(key, mods, text) {
            Wish::None => return Action::None,
            Wish::Paste => return Action::Paste,
            Wish::Copy(text) => return Action::Copy(text),
            Wish::Leave => self.leave_plan(),
            Wish::Send => self.keep_plan(),
            Wish::Redraw => {
                form.arrange(area);
                form.show_caret(area);
            }
        }
        Action::Redraw
    }
}
