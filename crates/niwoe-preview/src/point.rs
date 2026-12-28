//! What the pointer does: the bar, the text, the page, the thumb.

use niwoe_scene::keys::Mods;
use niwoe_scene::window::Button;

use crate::app::{near, Action, App, M};
use crate::bar::{self, Item};
use crate::edit::Pos;

/// What the pointer looks like.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Arrow,
    Text,
    Hand,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Drag {
    None,
    /// Selecting: by characters, words or lines, from this place on.
    Text(u32, (Pos, Pos)),
    Page(usize),
    /// On the pages of a PDF, from this place on.
    Sheet(Pos),
    /// Turning and moving a body, from the last place on.
    Turn(f64, f64),
    Shift(f64, f64),
    /// Choosing cells of a table.
    Cells,
    /// Where the thumb was taken.
    Thumb(f32),
    /// The bar was pressed: from here on the window moves.
    Bar(f64, f64),
}

impl App {
    /// The bar lies over the text while the pointer is in the window, and
    /// while something is searched.
    pub fn bar_shown(&self) -> bool {
        self.inside || self.search.is_some() || !self.ready()
    }

    fn on_bar(&self, x: f64, y: f64) -> bool {
        let area = bar::layout(self).area;
        let offered = bar::offer(self).is_some_and(|o| o.area.contains(x, y));
        let tabs = self.tabs().is_some_and(|t| t.area.contains(x, y));
        offered || tabs || (self.bar_shown() && area.contains(x, y))
    }

    /// The button there, of the bar or of what is offered.
    fn button(&self, x: f64, y: f64) -> Option<Item> {
        let layout = bar::layout(self);
        if self.bar_shown() && layout.area.contains(x, y) {
            return layout.at(x, y);
        }
        if let Some(tab) = self.tab_at(x, y) {
            return Some(Item::Tab(tab));
        }
        let items = bar::offer(self)?.items;
        items.iter().find(|i| i.1.contains(x, y)).map(|i| i.0)
    }

    pub fn shape(&self) -> Shape {
        let (x, y) = self.pointer;
        let _scale = self.scaled();
        if self.card.is_some() || !self.ready() {
            return Shape::Arrow;
        }
        match self.drag {
            Drag::Text(..) | Drag::Page(_) | Drag::Sheet(_) => return Shape::Text,
            Drag::Turn(..) | Drag::Shift(..) | Drag::Thumb(_) | Drag::Bar(..) | Drag::Cells => {
                return Shape::Arrow
            }
            Drag::None => {}
        }
        if self.on_bar(x, y) {
            return match self.hover {
                Some(Item::Field) => Shape::Text,
                _ => Shape::Arrow,
            };
        }
        if self.model.is_some() || self.book.is_some() || self.on_thumb(x, y) {
            return Shape::Arrow;
        }
        if self.link.is_some() {
            return Shape::Hand;
        }
        if let Some(sheets) = &self.sheets {
            return match sheets.on_text(x as f32, y as f32) {
                true => Shape::Text,
                false => Shape::Arrow,
            };
        }
        Shape::Text
    }

    fn on_thumb(&self, x: f64, y: f64) -> bool {
        self.thumb().is_some() && {
            let track = self.track();
            x as f32 >= track.x - 4.0 && y as f32 >= track.y
        }
    }

    /// The place of the text under a point of the window.
    fn text_at(&self, x: f64, y: f64) -> Pos {
        let row = (y as f32 - M.top as f32 + self.scroll.1) / self.line_height();
        if row < 0.0 {
            return self.editor.in_row(0, 0.0, &self.wrap);
        }
        let row = row as usize;
        if row >= self.wrap.rows() {
            return self.editor.end();
        }
        let cell = (x as f32 - self.text_left() + self.scroll.0) / self.cell;
        self.editor.in_row(row, cell, &self.wrap)
    }

    fn page_at(&mut self, x: f64, y: f64) -> usize {
        let (left, down) = (self.page_left(), self.page_scroll);
        let App { page, faces, .. } = self;
        let Some(page) = page else { return 0 };
        page.at(faces, x as f32 - left, y as f32 - M.top as f32 + down)
    }

    fn link_at(&self, x: f64, y: f64) -> Option<String> {
        let page = self.page.as_ref().filter(|_| self.shown)?;
        let x = x as f32 - self.page_left();
        let y = y as f32 - M.top as f32 + self.page_scroll;
        let link = page.piece(x, y)?.look.link?;
        page.links.get(link).cloned()
    }

    /// The pointer is here now; whether something looks different.
    pub fn moved(&mut self, x: f64, y: f64) -> Action {
        let _scale = self.scaled();
        let was = (self.inside, self.hover, self.link.clone());
        self.pointer = (x, y);
        self.inside = true;
        if let Some(card) = &mut self.card {
            let hover = card.at(x, y);
            let same = card.hover == hover && was.0;
            card.hover = hover;
            return if same { Action::None } else { Action::Redraw };
        }
        match self.drag {
            Drag::Bar(fx, fy) => {
                if (x - fx).hypot(y - fy) < M.drag {
                    return Action::None;
                }
                self.drag = Drag::None;
                self.pressed = None;
                return Action::Move;
            }
            Drag::Thumb(at) => {
                let track = self.track();
                let h = self.thumb().map_or(0.0, |t| t.h);
                let share = (y as f32 - at - track.y) / (track.h - h).max(1.0);
                self.scroll_to(share * self.depth());
                return Action::Redraw;
            }
            Drag::Text(..) | Drag::Page(_) | Drag::Sheet(_) | Drag::Cells => {
                self.drag_on();
                return Action::Redraw;
            }
            Drag::Turn(..) | Drag::Shift(..) => return self.drag_solid(x, y),
            Drag::None => {}
        }
        let on_bar = self.on_bar(x, y);
        self.hover = on_bar.then(|| self.button(x, y)).flatten();
        let free = !on_bar && !self.on_thumb(x, y);
        self.link = free.then(|| self.link_at(x, y)).flatten();
        match was == (true, self.hover, self.link.clone()) {
            true => Action::None,
            false => Action::Redraw,
        }
    }

    /// Select up to where the pointer is.
    fn drag_on(&mut self) {
        let (x, y) = self.pointer;
        match self.drag {
            Drag::Text(clicks, (a, b)) => {
                let to = self.text_at(x, y);
                let (from, end) = match clicks {
                    1 => (to, to),
                    2 => self.editor.word(to),
                    _ => self.editor.whole_line(to.line),
                };
                if from < a {
                    self.editor.select(b, from);
                } else {
                    self.editor.select(a, end.max(b));
                }
            }
            Drag::Cells => self.drag_cells(),
            Drag::Page(from) => self.picked = (from, self.page_at(x, y)),
            Drag::Sheet(from) => {
                if let Some(sheets) = &mut self.sheets {
                    sheets.picked = (from, sheets.place(x as f32, y as f32));
                }
            }
            _ => {}
        }
    }

    /// Selecting past the upper or lower edge: the text goes on by itself.
    pub fn pulls(&self) -> bool {
        let selecting = matches!(
            self.drag,
            Drag::Text(..) | Drag::Page(_) | Drag::Sheet(_) | Drag::Cells
        );
        selecting && self.pull() != 0.0
    }

    fn pull(&self) -> f32 {
        let y = self.pointer.1 as f32;
        let top = (M.top / 2) as f32;
        let low = self.height - (M.bottom / 2) as f32;
        let by = (y - top).min(0.0) + (y - low).max(0.0);
        by.clamp(-60.0, 60.0)
    }

    pub fn pulled(&mut self) -> bool {
        if !self.pulls() {
            return false;
        }
        let _scale = self.scaled();
        let moved = self.scroll_to(self.down() + self.pull());
        self.drag_on();
        moved
    }

    pub fn left(&mut self) -> bool {
        let was = std::mem::replace(&mut self.inside, false);
        self.hover = None;
        self.link = None;
        was
    }

    pub fn press(&mut self, x: f64, y: f64, time: u32, mods: Mods) -> Action {
        let _scale = self.scaled();
        self.pointer = (x, y);
        if let Some(card) = &self.card {
            return match card.at(x, y).map(|i| card.buttons[i].0) {
                Some(answer) => self.answer(answer),
                None => Action::None,
            };
        }
        self.told = None;
        if self.on_bar(x, y) {
            self.pressed = self.button(x, y);
            match self.pressed {
                // The second press on the bar fills the screen.
                None if self.frame.fill && self.presses.twice() => {
                    return Action::Frame(Button::Fill);
                }
                None => self.drag = Drag::Bar(x, y),
                Some(Item::Field) => self.press_field(x),
                _ => {}
            }
            return Action::Redraw;
        }
        if !self.ready() {
            self.drag = Drag::Bar(x, y);
            return Action::None;
        }
        if let Some(search) = &mut self.search {
            search.on = false;
        }
        if self.on_thumb(x, y) {
            let thumb = self.thumb().unwrap_or_default();
            let y = y as f32;
            let within = y >= thumb.y && y < thumb.bottom();
            let at = if within { y - thumb.y } else { thumb.h / 2.0 };
            self.drag = Drag::Thumb(at);
            return self.moved(x, f64::from(y));
        }
        let (then, fx, fy, count) = self.clicks;
        let near = (x - fx).hypot(y - fy) < M.drag;
        let again = near && time.wrapping_sub(then) < M.double;
        let count = if again { count % 3 + 1 } else { 1 };
        self.clicks = (time, x, y, count);
        if self.model.is_some() {
            return self.press_solid(x, y, count, mods.shift);
        }
        if self.sheets.is_some() {
            return self.press_sheet(x as f32, y as f32, count, mods);
        }
        if self.book.is_some() {
            return self.press_book(x, y, mods.shift);
        }
        if self.shown {
            return self.press_page(x, y, count, mods);
        }
        let to = self.text_at(x, y);
        let place = match count {
            1 if mods.shift => {
                self.editor.put(to, true);
                (self.editor.anchor, self.editor.anchor)
            }
            1 => (to, to),
            2 => self.editor.word(to),
            _ => self.editor.whole_line(to.line),
        };
        if !(count == 1 && mods.shift) {
            self.editor.select(place.0, place.1);
        }
        self.drag = Drag::Text(count, place);
        Action::Redraw
    }

    fn press_page(&mut self, x: f64, y: f64, count: u32, mods: Mods) -> Action {
        let at = self.page_at(x, y);
        let from = if mods.shift { self.picked.0 } else { at };
        self.picked = (from, at);
        self.drag = Drag::Page(from);
        if count > 1 {
            if let Some(page) = &self.page {
                let word = page.word(at);
                self.picked = (word.start, word.end);
                self.drag = Drag::None;
            }
        }
        Action::Redraw
    }

    fn press_sheet(&mut self, x: f32, y: f32, count: u32, mods: Mods) -> Action {
        let Some(sheets) = &mut self.sheets else {
            return Action::None;
        };
        sheets.offered = false;
        let at = sheets.place(x, y);
        if count > 1 {
            sheets.picked = sheets.around(x, y, count > 2);
            sheets.offered = sheets.picked.0 != sheets.picked.1;
            return Action::Redraw;
        }
        let from = if mods.shift { sheets.picked.0 } else { at };
        sheets.picked = (from, at);
        self.drag = Drag::Sheet(from);
        Action::Redraw
    }

    fn press_field(&mut self, x: f64) {
        let Some(area) = bar::layout(self).of(Item::Field) else {
            return;
        };
        if let Some(search) = &mut self.search {
            let left = area.x + crate::render::FIELD_LEFT;
            search.on = true;
            search.field.click(x as f32 - left, M.label, false);
        }
    }

    pub fn release(&mut self, x: f64, y: f64) -> Action {
        let _scale = self.scaled();
        let drag = std::mem::replace(&mut self.drag, Drag::None);
        if let Some(item) = self.pressed.take() {
            let on = self.on_bar(x, y) && self.button(x, y) == Some(item);
            let action = if on { self.used(item) } else { Action::Redraw };
            self.sync();
            return action;
        }
        if let (Drag::Sheet(_), Some(sheets)) = (drag, &mut self.sheets) {
            sheets.offered = sheets.picked.0 != sheets.picked.1;
            return Action::Redraw;
        }
        // A link opens when it was clicked, not when text was selected.
        if let (Drag::Page(_), Some(link)) = (drag, self.link_at(x, y)) {
            if self.picked.0 == self.picked.1 && self.clicks.3 == 1 {
                return self.follow(&link);
            }
        }
        Action::Redraw
    }

    fn follow(&mut self, link: &str) -> Action {
        if let Some(name) = link.strip_prefix('#') {
            let plain = niwoe_folder::uri::to_path(&format!("file:///{name}"));
            let plain = plain.as_deref().and_then(|p| p.to_str());
            let name = plain.and_then(|p| p.strip_prefix('/')).unwrap_or(name);
            let page = self.page.as_ref();
            let head = page.and_then(|p| p.heads.iter().find(|h| h.0 == name));
            if let Some(top) = head.map(|h| h.1) {
                self.scroll_to(top);
            }
            return Action::Redraw;
        }
        let low = link.to_ascii_lowercase();
        if ["http://", "https://", "mailto:"]
            .iter()
            .any(|s| low.starts_with(s))
        {
            return Action::Follow(link.to_owned());
        }
        let dir = self.path.as_deref().and_then(|p| p.parent());
        match dir.and_then(|dir| near(dir, link)) {
            Some(path) => Action::File(path),
            None => Action::Redraw,
        }
    }

    fn used(&mut self, item: Item) -> Action {
        match item {
            Item::Frame(Button::Close) => self.close(),
            Item::Frame(button) => Action::Frame(button),
            Item::Save => self.save(),
            Item::Search => self.find(),
            Item::Before => self.step(false),
            Item::Next => self.step(true),
            Item::View => self.show(true),
            Item::Edit => self.show(false),
            Item::Bold => self.formatted(|e| e.around("**")),
            Item::Slanted => self.formatted(|e| e.around("*")),
            Item::Head => self.formatted(|e| e.heading()),
            Item::List => self.formatted(|e| e.list()),
            Item::Wrap => {
                // The same line stays at the top.
                let row = (self.scroll.1 / self.line_height()) as usize;
                let (line, _) = self.wrap.line(row);
                self.wrapped = !self.wrapped;
                self.sync();
                let row = self.wrap.first(line);
                self.scroll_to(row as f32 * self.line_height());
                Action::Redraw
            }
            Item::Smaller | Item::Larger if self.model.is_some() => {
                let step = if item == Item::Larger {
                    M.zoom_step
                } else {
                    1.0 / M.zoom_step
                };
                self.zoom_solid(step, (self.width / 2.0, self.height / 2.0))
            }
            Item::Again => self.view_again(),
            Item::Smaller => self.zoomed(Some(1.0 / M.zoom_step), self.height / 2.0),
            Item::Larger => self.zoomed(Some(M.zoom_step), self.height / 2.0),
            Item::Print => Action::Print,
            Item::Office => Action::Office,
            Item::Tab(i) => self.open_sheet(i),
            Item::Copy => {
                if let Some(sheets) = &mut self.sheets {
                    sheets.offered = false;
                }
                Action::Copy(self.picked_text())
            }
            Item::Find => self.find(),
            Item::Field | Item::Pages => Action::Redraw,
        }
    }

    /// The wheel or a touchpad, in pixels.
    pub fn scrolled(&mut self, sideways: bool, by: f32) -> bool {
        if self.card.is_some() || !self.ready() {
            return false;
        }
        let _scale = self.scaled();
        if !sideways {
            let moved = self.scroll_to(self.down() + by);
            if moved && self.drag == Drag::None {
                let (x, y) = self.pointer;
                self.moved(x, y);
            }
            return moved;
        }
        if self.book.is_some() {
            return self.book_scrolled(true, by);
        }
        if let Some(sheets) = &mut self.sheets {
            let to = (sheets.scroll.0 + by).clamp(0.0, sheets.reach());
            return std::mem::replace(&mut sheets.scroll.0, to) != to;
        }
        if self.shown || self.wrapped {
            return false;
        }
        let to = (self.scroll.0 + by).clamp(0.0, self.reach().max(self.scroll.0));
        std::mem::replace(&mut self.scroll.0, to) != to
    }
}
