//! The page of a day: the appointments on it, and the one that is open.

use niwoe_i18n::t;
use niwoe_scene::draw::line_height;
use niwoe_scene::input::wrap;
use niwoe_scene::kit::Rect;
use niwoe_tokens::Input;

use super::app::{App, M};
use super::dates::{title_of, Entry, When, D};
use super::render_writing::sign_room;

impl App {
    /// Breaks what stands there for a page so wide.
    pub fn arrange_day(&mut self, width: f32) {
        let inset = M.card_pad as f32 + D.stripe as f32;
        let room = width - inset - M.card_pad as f32;
        let (line, small) = (line_height(M.text), line_height(M.small));
        let gap = M.gap_small as f32;
        let said = self.dates.said.as_deref().unwrap_or_default();
        let said = wrap(said, M.text, width - sign_room());
        let high = said.len() as f32 * line;
        self.dates.warning = (Rect::new(0.0, 0.0, width, high), said);
        let mut top = if high > 0.0 { high + gap } else { 0.0 };
        let mut entries = Vec::new();
        for (which, h) in self.dates.on_day(self.dates.day) {
            let title = wrap(title_of(h), M.text, room);
            let (mut more, mut tools) = (Vec::new(), Vec::new());
            if self.dates.open == Some((h.event, h.start)) {
                if h.repeats {
                    more.push(t!("Repeats").to_owned());
                }
                if let Some(calendar) = self.dates.calendar(h.calendar) {
                    more.extend(wrap(&calendar.name, M.small, room));
                }
                for line in h.notes.lines() {
                    match line.trim().is_empty() {
                        true => more.push(String::new()),
                        false => more.extend(wrap(line, M.small, room)),
                    }
                }
                if let Some(why) = self.is_fixed(h) {
                    more.push(String::new());
                    more.extend(wrap(why, M.small, room));
                }
                tools = self.entry_tools(h);
            }
            let lines = 1 + usize::from(!h.place.is_empty()) + more.len();
            let apart = if more.is_empty() { 2.0 } else { 3.0 };
            let mut height = title.len() as f32 * line + lines as f32 * small + apart * gap;
            for (_, _, r) in &mut tools {
                (r.x, r.y) = (r.x + inset, top + height);
            }
            if !tools.is_empty() {
                height += Input::DEFAULT.button as f32 + gap;
            }
            entries.push(Entry {
                which,
                top,
                height,
                title,
                more,
                tools,
            });
            top += height + gap;
        }
        self.dates.entries = entries;
        self.dates.height = top;
    }

    /// Where a button of the open appointment is in the window.
    pub fn tool_place(&self, what: When) -> Option<Rect> {
        let list = self.day_list();
        let mut all = self.dates.entries.iter().flat_map(|e| &e.tools);
        let (_, _, r) = all.find(|t| t.0 == what)?;
        let y = list.y + r.y - self.dates.scroll.0;
        Some(Rect::new(list.x + r.x, y, r.w, r.h))
    }
}
