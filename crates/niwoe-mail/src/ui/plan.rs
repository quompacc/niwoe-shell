//! The page an appointment is written down on: its fields, what stands in
//! them, and what the keys do there.

use chrono::{Days, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta, Timelike};
use niwoe_i18n::t;
use niwoe_mail::cal::change::{Every, Job, Plan};
use niwoe_mail::cal::write::NotDone;
use niwoe_mail::cal::Happening;
use niwoe_scene::area;
use niwoe_scene::draw::line_height;
use niwoe_scene::field::{Edit, Field};
use niwoe_scene::input::{button_width, inner, wrap};
use niwoe_scene::keys::{Key, Mods};
use niwoe_scene::kit::Rect;
use niwoe_scene::scroll::Scroll;
use niwoe_tokens::Input;

use super::app::M;
use super::dates::D;
use super::plan_words::{date_word, hour_word, not_done, read_day, read_hour, word};
use super::render_writing::sign_room;
use super::typing::{clip, plain, Broken, Wish};

const I: Input = Input::DEFAULT;

/// A part of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bit {
    Title,
    WholeDay,
    FromDay,
    FromHour,
    ToDay,
    ToHour,
    Every,
    Calendar,
    Place,
    Notes,
    Cancel,
    Save,
}

impl Bit {
    /// Something is typed there.
    pub fn writes(self) -> bool {
        use Bit::*;
        matches!(
            self,
            Title | FromDay | FromHour | ToDay | ToHour | Place | Notes
        )
    }

    fn is_time(self) -> bool {
        matches!(
            self,
            Bit::FromDay | Bit::FromHour | Bit::ToDay | Bit::ToHour
        )
    }
}

pub struct Planning {
    /// The one that is changed, and how it was; none when it is new.
    old: Option<(i64, Plan)>,
    /// What a new one is called at the provider, also at a second try.
    name: String,
    pub calendar: i64,
    /// Its times cannot be changed here.
    pub series: bool,
    pub every: Option<Every>,
    pub whole_day: bool,
    /// Of whole days `end` is on the last one.
    start: NaiveDateTime,
    end: NaiveDateTime,
    title: Field,
    from_day: Field,
    from_hour: Field,
    to_day: Field,
    to_hour: Field,
    place: Field,
    notes: Field,
    pub focus: Bit,
    pub touched: bool,
    /// Why it is not kept.
    said: Option<String>,
    /// It is on its way to the provider, as this job.
    pub sends: Option<u64>,
    pub scroll: Scroll,
    broken: Broken,
    /// From the top left of the page, not scrolled.
    pub places: Vec<(Bit, Rect)>,
    pub warning: (Rect, Vec<String>),
    pub height: f32,
}

impl Planning {
    fn with(old: Option<(i64, Plan)>, name: String, calendar: i64, plan: &Plan) -> Planning {
        let mut end = plan.end;
        if plan.whole_day && plan.end > plan.start {
            end = plan.end - Days::new(1);
        }
        let mut page = Planning {
            old,
            name,
            calendar,
            series: false,
            every: plan.every,
            whole_day: plan.whole_day,
            start: plan.start,
            end,
            title: Field::new(&plan.title),
            from_day: Field::new(""),
            from_hour: Field::new(""),
            to_day: Field::new(""),
            to_hour: Field::new(""),
            place: Field::new(&plan.place),
            notes: Field::new(&plan.notes),
            focus: Bit::Title,
            touched: false,
            said: None,
            sends: None,
            scroll: Scroll::default(),
            broken: Broken::default(),
            places: Vec::new(),
            warning: (Rect::default(), Vec::new()),
            height: 0.0,
        };
        page.show_times();
        page
    }

    /// A new one: an hour on this day, the next one when it is today.
    pub fn new(name: String, calendar: i64, day: NaiveDate, now: NaiveDateTime) -> Planning {
        let hour = match now.date() == day {
            true => (now.hour() + 1).min(23),
            false => 9,
        };
        let start = day.and_time(NaiveTime::MIN) + TimeDelta::hours(hour.into());
        let plan = Plan {
            title: String::new(),
            place: String::new(),
            notes: String::new(),
            start,
            end: start + TimeDelta::hours(1),
            whole_day: false,
            every: None,
        };
        Planning::with(None, name, calendar, &plan)
    }

    pub fn change(h: &Happening) -> Planning {
        let plan = Plan {
            title: h.title.clone(),
            place: h.place.clone(),
            notes: h.notes.clone(),
            start: h.start,
            end: h.end,
            whole_day: h.whole_day,
            every: None,
        };
        let old = Some((h.event, plan.clone()));
        let mut page = Planning::with(old, String::new(), h.calendar, &plan);
        page.series = h.repeats;
        if h.whole_day {
            // The hours it gets when it is for some of the day only.
            let at = |day: NaiveDateTime, hour| day + TimeDelta::hours(hour);
            (page.start, page.end) = (at(page.start, 9), at(page.end, 10));
            page.show_times();
        }
        page
    }

    pub fn is_new(&self) -> bool {
        self.old.is_none()
    }

    /// The one that is changed.
    pub fn event(&self) -> Option<i64> {
        self.old.as_ref().map(|(event, _)| *event)
    }

    /// As it is written down now.
    pub fn plan(&self) -> Plan {
        let midnight = |at: NaiveDateTime| at.date().and_time(NaiveTime::MIN);
        let (start, end) = match self.whole_day {
            true => (midnight(self.start), midnight(self.end) + Days::new(1)),
            false => (self.start, self.end),
        };
        let mut plan = Plan {
            title: self.title.text.trim().to_owned(),
            place: self.place.text.trim().to_owned(),
            notes: self.notes.text.trim().to_owned(),
            start,
            end,
            whole_day: self.whole_day,
            every: self.every,
        };
        // A day without an end is a day.
        if let Some((_, old)) = &self.old {
            let same = old.whole_day && plan.whole_day && old.start == start;
            if same && old.end == old.start && end == start + Days::new(1) {
                plan.end = old.end;
            }
        }
        plan
    }

    pub fn field(&self, bit: Bit) -> Option<&Field> {
        Some(match bit {
            Bit::Title => &self.title,
            Bit::FromDay => &self.from_day,
            Bit::FromHour => &self.from_hour,
            Bit::ToDay => &self.to_day,
            Bit::ToHour => &self.to_hour,
            Bit::Place => &self.place,
            Bit::Notes => &self.notes,
            _ => return None,
        })
    }

    fn field_mut(&mut self, bit: Bit) -> Option<&mut Field> {
        Some(match bit {
            Bit::Title => &mut self.title,
            Bit::FromDay => &mut self.from_day,
            Bit::FromHour => &mut self.from_hour,
            Bit::ToDay => &mut self.to_day,
            Bit::ToHour => &mut self.to_hour,
            Bit::Place => &mut self.place,
            Bit::Notes => &mut self.notes,
            _ => return None,
        })
    }

    pub fn lines(&self) -> &[std::ops::Range<usize>] {
        &self.broken.lines
    }

    /// Whether anything can be pressed or typed there now.
    pub fn is_free(&self, bit: Bit) -> bool {
        let fixed = self.series && (bit.is_time() || bit == Bit::WholeDay);
        self.sends.is_none() && !fixed
    }

    /// The fields the keys go through, in their order.
    fn fields(&self) -> Vec<Bit> {
        let mut all = vec![Bit::Title];
        if !self.series {
            all.push(Bit::FromDay);
            all.extend((!self.whole_day).then_some(Bit::FromHour));
            all.push(Bit::ToDay);
            all.extend((!self.whole_day).then_some(Bit::ToHour));
        }
        all.extend([Bit::Place, Bit::Notes]);
        all
    }

    // ---- its times ----

    fn show_times(&mut self) {
        self.from_day.set(&date_word(self.start));
        self.from_hour.set(&hour_word(self.start));
        self.to_day.set(&date_word(self.end));
        self.to_hour.set(&hour_word(self.end));
    }

    /// The end goes along: it takes as long as before.
    fn begin_at(&mut self, start: NaiveDateTime) {
        self.end += start - self.start;
        self.start = start;
    }

    /// Takes over what stands in the field that is written in. `false` when
    /// it is no time.
    fn settle(&mut self) -> bool {
        let bit = self.focus;
        let from = matches!(bit, Bit::FromDay | Bit::FromHour);
        let is = if from { self.start } else { self.end };
        let Some(text) = self.field(bit).map(|f| f.text.clone()) else {
            return true;
        };
        let to = match bit {
            // Unchanged it keeps seconds nobody sees.
            Bit::FromDay | Bit::ToDay if text == date_word(is) => return true,
            Bit::FromHour | Bit::ToHour if text == hour_word(is) => return true,
            Bit::FromDay | Bit::ToDay => {
                read_day(&text, is.date()).map(|day| day.and_time(is.time()))
            }
            Bit::FromHour | Bit::ToHour => read_hour(&text).map(|hour| is.date().and_time(hour)),
            _ => return true,
        };
        let Some(to) = to else { return false };
        match from {
            true => self.begin_at(to),
            false => self.end = to,
        }
        self.show_times();
        true
    }

    /// On to another field; what is no time goes back to what it was.
    fn leave_field(&mut self) {
        if !self.settle() {
            self.show_times();
        }
    }

    /// A day was clicked beside the page.
    pub fn set_day(&mut self, day: NaiveDate) {
        if !self.is_free(Bit::FromDay) || day == self.start.date() {
            return;
        }
        self.leave_field();
        self.begin_at(day.and_time(self.start.time()));
        self.show_times();
        self.touched = true;
    }

    pub fn turn_whole_day(&mut self) {
        self.leave_field();
        self.whole_day = !self.whole_day;
        if !self.fields().contains(&self.focus) {
            self.focus = Bit::Title;
        }
        self.changed();
    }

    pub fn changed(&mut self) {
        (self.touched, self.said) = (true, None);
    }

    // ---- what becomes of it ----

    /// What is to be done at the provider. `None`: nothing is another than
    /// before, or something is wrong, and the page says so.
    pub fn job(&mut self) -> Option<Job> {
        if !self.settle() {
            self.said = Some(match self.focus {
                Bit::FromDay | Bit::ToDay => t!("This is no date.").into(),
                _ => t!("This is no time of day.").into(),
            });
            return None;
        }
        let plan = self.plan();
        if plan.end < plan.start {
            self.said = Some(t!("The end is before the beginning.").into());
            return None;
        }
        match &self.old {
            None => Some(Job::New {
                calendar: self.calendar,
                name: self.name.clone(),
                plan,
            }),
            Some((_, before)) if *before == plan => None,
            Some((event, before)) => Some(Job::Change {
                event: *event,
                before: before.clone(),
                plan,
            }),
        }
    }

    pub fn is_fine(&self) -> bool {
        self.said.is_none()
    }

    pub fn failed(&mut self, why: NotDone) {
        (self.sends, self.said) = (None, Some(not_done(why)));
    }

    // ---- where things are ----

    /// How wide the names beside the fields are.
    fn label() -> f32 {
        let words = [Bit::FromDay, Bit::ToDay, Bit::Every, Bit::Calendar];
        let widths = words.map(|b| niwoe_ui::measure_text(word(b), M.text).0 as f32);
        widths.into_iter().fold(0.0, f32::max) + M.gap_small as f32
    }

    pub fn arrange(&mut self, view: Rect) {
        let (pad, gap) = (M.pad as f32, M.gap_small as f32);
        let (row, label) = (I.small_field as f32, Planning::label());
        let room = view.w - 2.0 * pad;
        let hint = self.series.then(|| t!("Changes go for the whole series. Its times can only be changed in another program so far."));
        let said = self.said.as_deref().or(hint).unwrap_or_default();
        let lines = wrap(said, M.text, room - sign_room());
        let h = lines.len() as f32 * line_height(M.text);
        let mut y = 0.0;
        self.warning = (Rect::new(pad, y, room, h), lines);
        if h > 0.0 {
            y += h + gap;
        }
        self.places.clear();
        let mut line = |parts: &[(Bit, f32, f32)]| {
            let place = |(bit, x, w): &(Bit, f32, f32)| (*bit, Rect::new(pad + x, y, *w, row));
            self.places.extend(parts.iter().map(place));
            y += row + gap;
        };
        line(&[(Bit::Title, 0.0, room)]);
        line(&[(Bit::WholeDay, 0.0, room)]);
        let fields = room - label;
        let day = ((fields - gap) * D.date_part).round();
        for (date, hour) in [(Bit::FromDay, Bit::FromHour), (Bit::ToDay, Bit::ToHour)] {
            let both = [
                (date, label, day),
                (hour, label + day + gap, fields - day - gap),
            ];
            line(&both[..if self.whole_day { 1 } else { 2 }]);
        }
        if self.old.is_none() {
            line(&[(Bit::Every, label, fields)]);
            line(&[(Bit::Calendar, label, fields)]);
        }
        line(&[(Bit::Place, 0.0, room)]);
        let y = y + I.caption as f32;
        let mut r = Rect::new(pad, y, room, 0.0);
        self.broken.fit(&self.notes.text, inner(r).w);
        let least = area::height(self.broken.lines.len().max(D.notes));
        r.h = least.max(view.h - y - gap);
        self.places.push((Bit::Notes, r));
        self.height = r.bottom() + gap;
        self.scroll.by(0.0, view.h, self.height);
    }

    fn place_of(&self, bit: Bit) -> Option<Rect> {
        let place = self.places.iter().find(|(b, _)| *b == bit);
        place.map(|(_, r)| *r)
    }

    /// Scroll so that the caret is seen.
    pub fn show_caret(&mut self, view: Rect) {
        let Some(mut r) = self.place_of(self.focus) else {
            return;
        };
        if self.focus == Bit::Notes {
            let (i, _) = area::caret(&self.notes.text, self.lines(), self.notes.caret);
            r.y += i as f32 * line_height(I.text);
            r.h = area::height(1);
        }
        self.scroll.show(r.y, r.bottom(), view.h);
    }

    // ---- what is done ----

    /// Put the caret where the pointer is; `x`, `y` within the page.
    pub fn click(&mut self, bit: Bit, x: f32, y: f32, extend: bool) {
        let Some(r) = self.place_of(bit).map(inner).filter(|_| self.is_free(bit)) else {
            return;
        };
        if self.focus != bit {
            self.leave_field();
            self.focus = bit;
        }
        if bit == Bit::Notes {
            let dy = y + self.scroll.0 - r.y - I.pad as f32;
            let to = area::nearest(&self.notes.text, self.lines(), x - r.x, dy);
            self.notes.caret = to;
            if !extend {
                self.notes.anchor = to;
            }
        } else if let Some(field) = self.field_mut(bit) {
            field.click(x - r.x, I.text, extend);
        }
    }

    pub fn pasted(&mut self, text: &str) {
        let (focus, free) = (self.focus, self.sends.is_none());
        if let Some(field) = self.field_mut(focus).filter(|_| free) {
            field.insert(&plain(text, focus == Bit::Notes));
            self.changed();
        }
    }

    fn step(&mut self, back: bool) {
        self.leave_field();
        let all = self.fields();
        let now = all.iter().position(|b| *b == self.focus).unwrap_or(0);
        let by = if back { all.len() - 1 } else { 1 };
        self.focus = all[(now + by) % all.len()];
        if self.focus != Bit::Notes {
            if let Some(field) = self.field_mut(self.focus) {
                field.select_all();
            }
        }
    }

    pub fn key(&mut self, key: Key, mods: Mods, text: &str) -> Wish {
        if self.sends.is_some() {
            return Wish::None;
        }
        let long = self.focus == Bit::Notes;
        match key {
            Key::Escape => return Wish::Leave,
            Key::Enter | Key::Char('s') if mods.ctrl => return Wish::Send,
            Key::Enter | Key::Tab if !long || key == Key::Tab => {
                self.step(mods.shift);
                return Wish::Redraw;
            }
            _ => {}
        }
        if let Some((wish, cut)) = clip(self.field_mut(self.focus), key, mods) {
            if cut {
                self.changed();
            }
            return wish;
        }
        let edit = match long {
            true => self.broken.key(&mut self.notes, key, mods, text),
            false => {
                let field = self.field_mut(self.focus);
                field.map_or(Edit::Pass, |f| f.key(key, mods, text))
            }
        };
        match edit {
            Edit::Pass => return Wish::None,
            Edit::Moved => {}
            Edit::Changed => self.changed(),
        }
        Wish::Redraw
    }
}

/// The two buttons at the foot of `page`.
pub fn buttons(page: Rect) -> [(Bit, Rect); 2] {
    let (pad, h) = (M.pad as f32, I.button as f32);
    let y = page.bottom() - M.gap as f32 - h;
    let w = |bit| button_width(word(bit));
    let save = Rect::new(page.right() - pad - w(Bit::Save), y, w(Bit::Save), h);
    let x = save.x - M.gap_small as f32 - w(Bit::Cancel);
    [
        (Bit::Cancel, Rect::new(x, y, w(Bit::Cancel), h)),
        (Bit::Save, save),
    ]
}
