//! The window without Wayland: the file, how it is shown, what the user
//! does with it. Keys are in `keys.rs`, the pointer in `point.rs`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use niwoe_i18n::t;
use niwoe_scene::kit::Rect;
use niwoe_tokens::Preview;
use niwoe_ui::Scale;
use tiny_skia::Pixmap;

use crate::bar;
use crate::book::Book;
use crate::card::Card;
use crate::edit::{Editor, Pos};
use crate::faces::{Face, Faces};
use crate::file::{Format, Stamp};
use crate::mark;
use crate::model::Model;
use crate::office::Paper;
use crate::page::{self, Page};
use crate::search::Search;
use crate::sheets::Sheets;
use crate::syntax::{Lang, States};
use crate::wrap::Wrap;

pub const M: Preview = Preview::DEFAULT;
/// Larger Markdown is shown as text only.
pub const PAGE_BYTES: usize = 4 << 20;
/// Pictures of one page that are read.
const PICTURES: usize = 64;

/// What the window has to do outside of itself.
#[derive(Debug, PartialEq)]
pub enum Action {
    None,
    Redraw,
    /// The body is seen from elsewhere: its next picture is to be drawn.
    View,
    Close,
    Move,
    Copy(String),
    Paste,
    Save,
    /// Ask under which name.
    SaveAs,
    /// Read the file again.
    Load,
    /// Open this address outside, or this file.
    Follow(String),
    File(PathBuf),
    Print,
    /// Open the file with LibreOffice, or get it from the store.
    Office,
}

#[derive(Debug, PartialEq)]
pub enum State {
    Loading,
    /// Nothing can be shown, and why.
    Failed(String),
    Ready,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Plain,
    Source(Lang),
    Markdown,
    Pdf,
    Solid,
    Office,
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

pub enum Picture {
    Wanted,
    Asked,
    There(Arc<Pixmap>, f32, f32),
    Missing,
}

pub struct App {
    pub width: f32,
    pub height: f32,
    scale: Scale,
    pub faces: Faces,
    /// Width of a character of the fixed face.
    pub cell: f32,

    pub path: Option<PathBuf>,
    pub name: String,
    pub kind: Kind,
    pub state: State,
    pub format: Format,
    pub stamp: Option<Stamp>,

    pub editor: Editor,
    pub wrap: Wrap,
    /// Long lines are broken.
    pub wrapped: bool,
    pub states: States,
    pub scroll: (f32, f32),

    /// Markdown is shown as a page, not as text.
    pub shown: bool,
    pub page: Option<Page>,
    pub page_scroll: f32,
    /// Selected bytes of the page's text.
    pub picked: (usize, usize),
    pub pictures: HashMap<String, Picture>,
    /// The pages of a PDF; then there is no text to edit.
    pub sheets: Option<Sheets>,
    /// A body, turned with the pointer; no text either.
    pub model: Option<Model>,
    /// A text or a table of an office program, only to look at.
    pub paper: Option<Paper>,
    pub book: Option<Book>,
    /// LibreOffice is there to change it.
    pub office: bool,

    pub inside: bool,
    pub pointer: (f64, f64),
    pub hover: Option<bar::Item>,
    pub pressed: Option<bar::Item>,
    pub drag: Drag,
    /// The last press: when, where, the how manieth.
    pub clicks: (u32, f64, f64, u32),
    /// Where the link under the pointer leads.
    pub link: Option<String>,

    pub search: Option<Search>,
    pub card: Option<Card>,
    pub told: Option<String>,
    /// The state of the text that is being written.
    pub saving: Option<usize>,
    /// Close once it is written.
    pub closing: bool,
    /// What was typed goes when the file is read again.
    pub give_up: bool,
}

/// What a page shows of a file that may be one.
fn kind_of(name: &str, first: &str) -> Kind {
    match Lang::of(name, first) {
        Some(Lang::Markdown) => Kind::Markdown,
        Some(lang) => Kind::Source(lang),
        None => Kind::Plain,
    }
}

impl App {
    pub fn new(path: Option<PathBuf>, faces: Faces) -> App {
        let state = match path {
            Some(_) => State::Loading,
            None => State::Ready,
        };
        let mut app = App {
            width: 0.0,
            height: 0.0,
            scale: Scale::ONE,
            faces,
            cell: 0.0,
            path: None,
            name: String::new(),
            kind: Kind::Plain,
            state,
            format: Format::default(),
            stamp: None,
            editor: Editor::new(""),
            wrap: Wrap::default(),
            wrapped: true,
            states: States::default(),
            scroll: (0.0, 0.0),
            shown: false,
            page: None,
            page_scroll: 0.0,
            picked: (0, 0),
            pictures: HashMap::new(),
            sheets: None,
            model: None,
            paper: None,
            book: None,
            office: false,
            inside: false,
            pointer: (0.0, 0.0),
            hover: None,
            pressed: None,
            drag: Drag::None,
            clicks: (0, 0.0, 0.0, 0),
            link: None,
            search: None,
            card: None,
            told: None,
            saving: None,
            closing: false,
            give_up: false,
        };
        app.named(path);
        app
    }

    /// The file has this path now.
    pub fn named(&mut self, path: Option<PathBuf>) {
        let name = path.as_deref().and_then(Path::file_name);
        self.name = match name {
            Some(name) => name.to_string_lossy().into_owned(),
            None => t!("New text").to_owned(),
        };
        self.path = path;
        let first = self.editor.lines.first().map_or("", String::as_str);
        let kind = kind_of(&self.name, first);
        if kind != self.kind {
            self.kind = kind;
            self.wrapped = !matches!(kind, Kind::Source(_));
            self.shown &= kind == Kind::Markdown;
            self.states = States::default();
        }
    }

    pub fn title(&self) -> String {
        self.name.clone()
    }

    pub fn lang(&self) -> Option<Lang> {
        match self.kind {
            Kind::Plain | Kind::Pdf | Kind::Solid | Kind::Office => None,
            Kind::Source(lang) => Some(lang),
            Kind::Markdown => Some(Lang::Markdown),
        }
    }

    pub fn numbered(&self) -> bool {
        matches!(self.kind, Kind::Source(_))
    }

    pub fn ready(&self) -> bool {
        self.state == State::Ready
    }

    pub fn dirty(&self) -> bool {
        self.ready() && self.editor.dirty()
    }

    // ---- sizes ----

    pub fn resize(&mut self, width: f32, height: f32) {
        (self.width, self.height) = (width, height);
        self.page = None;
        self.sync();
    }

    pub fn rescale(&mut self, scale: Scale) {
        if self.scale != scale || self.cell == 0.0 {
            self.scale = scale;
            self.cell = 0.0;
            self.page = None;
            self.sync();
        }
    }

    /// Measures are taken at the scale of the screen.
    pub fn scaled(&self) -> niwoe_ui::scale::Entered {
        niwoe_ui::scale::enter(self.scale)
    }

    pub fn factor(&self) -> f32 {
        self.scale.factor()
    }

    pub fn line_height(&self) -> f32 {
        M.code_line as f32
    }

    /// Where the text begins at the left.
    pub fn text_left(&self) -> f32 {
        let left = if self.numbered() {
            M.numbers
        } else {
            M.text_side
        };
        left as f32
    }

    /// Room for text, in cells.
    pub fn columns(&self) -> u32 {
        let right = if self.numbered() {
            M.numbers_gap
        } else {
            M.text_side
        };
        let room = self.width - self.text_left() - right as f32;
        (room / self.cell.max(1.0)).max(8.0) as u32
    }

    pub fn page_left(&self) -> f32 {
        let room = self.width - 2.0 * M.page_side as f32;
        M.page_side as f32 + ((room - M.page_width as f32) / 2.0).max(0.0)
    }

    fn page_room(&self) -> f32 {
        (self.width - 2.0 * M.page_side as f32).min(M.page_width as f32)
    }

    fn content(&self) -> f32 {
        if self.model.is_some() {
            return 0.0;
        }
        if self.book.is_some() {
            return self.height + self.book_reach().1;
        }
        let room = (M.top + M.bottom) as f32;
        if let Some(sheets) = &self.sheets {
            return sheets.height;
        }
        room + match &self.page {
            Some(page) if self.shown => page.height,
            _ => self.wrap.rows() as f32 * self.line_height(),
        }
    }

    /// How far one can scroll down.
    pub fn depth(&self) -> f32 {
        (self.content() - self.height).max(0.0)
    }

    pub fn down(&self) -> f32 {
        if let Some(sheet) = self.book.as_ref().and_then(Book::sheet) {
            sheet.scroll.1
        } else if let Some(sheets) = &self.sheets {
            sheets.scroll.1
        } else if self.shown {
            self.page_scroll
        } else {
            self.scroll.1
        }
    }

    pub fn scroll_to(&mut self, y: f32) -> bool {
        let to = y.clamp(0.0, self.depth()).round();
        let now = if let Some(sheet) = self.book.as_mut().and_then(Book::sheet_mut) {
            &mut sheet.scroll.1
        } else if let Some(sheets) = &mut self.sheets {
            &mut sheets.scroll.1
        } else if self.shown {
            &mut self.page_scroll
        } else {
            &mut self.scroll.1
        };
        let moved = *now != to;
        *now = to;
        moved
    }

    /// The thumb at the right edge, if there is more than fits.
    pub fn thumb(&self) -> Option<Rect> {
        let depth = self.depth();
        if depth <= 0.0 || !self.ready() {
            return None;
        }
        let track = self.track();
        let share = self.height / (self.height + depth);
        let h = (track.h * share).max(M.thumb_least as f32).min(track.h);
        let y = track.y + (track.h - h) * (self.down() / depth);
        Some(Rect::new(track.x, y, track.w, h))
    }

    pub fn track(&self) -> Rect {
        let margin = M.bar_margin as f32;
        let top = 2.0 * margin + M.bar as f32;
        let w = M.thumb as f32;
        let x = self.width - w - 4.0;
        Rect::new(x, top, w, self.height - top - margin)
    }

    // ---- keeping up ----

    /// After every change: rows, colours, page and places found follow
    /// the text.
    pub fn sync(&mut self) {
        if self.width <= 0.0 {
            return;
        }
        if self.model.is_some() {
            return;
        }
        let _scale = self.scaled();
        if self.book.is_some() {
            return self.lay_book();
        }
        if self.sheets.is_some() {
            self.lay_sheets();
            self.scroll_to(self.down());
            return;
        }
        if self.cell == 0.0 {
            self.cell = self.faces.width(Face::Fixed, "0", M.code).max(1.0);
        }
        let touched = std::mem::take(&mut self.editor.touched);
        let width = self.wrapped.then(|| self.columns());
        for t in &touched {
            self.states.forget(t.line);
        }
        if !self.wrap.is(width) {
            self.wrap = Wrap::new(&self.editor.lines, width);
        } else if let [t] = touched[..] {
            self.wrap.replace(&self.editor.lines, t.line, t.old, t.new);
        } else if !touched.is_empty() {
            // Several at once: later ones do not fit the lines of before.
            self.wrap = Wrap::new(&self.editor.lines, width);
        }
        if !touched.is_empty() {
            self.page = None;
        }
        if self.shown && self.page.is_none() {
            self.set_page();
        }
        if !touched.is_empty() {
            self.look_up();
        }
        self.scroll_to(self.down());
        if self.wrapped {
            self.scroll.0 = 0.0;
        }
    }

    fn set_page(&mut self) {
        let room = self.page_room();
        let App {
            faces,
            pictures,
            paper,
            editor,
            ..
        } = self;
        let read;
        let doc = match paper {
            Some(paper) => &paper.text,
            None => {
                read = mark::read(&editor.text());
                &read
            }
        };
        let size = |address: &str| match pictures.get(address) {
            Some(Picture::There(_, w, h)) => Some((*w, *h)),
            Some(Picture::Missing) => Some((0.0, 0.0)),
            _ => None,
        };
        let page = page::set(doc, room, faces, &size);
        for address in &page.pictures {
            if pictures.len() < PICTURES && !pictures.contains_key(address) {
                pictures.insert(address.clone(), Picture::Wanted);
            }
        }
        let end = page.plain.len();
        let fits = |at: usize| page.plain.is_char_boundary(at.min(end));
        if !(fits(self.picked.0) && fits(self.picked.1)) || self.picked.1 > end {
            self.picked = (0, 0);
        }
        self.page = Some(page);
    }

    /// Pictures of the page that are still to be read, as files.
    pub fn wanted(&mut self) -> Vec<(String, Option<PathBuf>)> {
        let dir = self.path.as_deref().and_then(Path::parent);
        let mut out = Vec::new();
        for (address, picture) in &mut self.pictures {
            if matches!(picture, Picture::Wanted) {
                *picture = Picture::Asked;
                out.push((address.clone(), dir.and_then(|d| near(d, address))));
            }
        }
        out
    }

    pub fn pictured(&mut self, address: String, picture: Picture) {
        self.pictures.insert(address, picture);
        self.page = None;
        self.sync();
    }

    /// Bring the caret into sight.
    pub fn reveal(&mut self) {
        self.sync();
        let line = self.line_height();
        let row = self.wrap.row(self.editor.caret);
        let y = M.top as f32 + row as f32 * line;
        let (top, low) = (M.top as f32, self.height - M.bottom as f32 - line);
        let down = self.scroll.1;
        if y - down < top {
            self.scroll_to(y - top);
        } else if y - down > low.max(top) {
            self.scroll_to(y - low.max(top));
        }
        if self.wrapped {
            return;
        }
        let caret = self.editor.caret;
        let text = &self.editor.lines[caret.line][..caret.at];
        let x = crate::cells::width(text) as f32 * self.cell;
        let room = self.columns() as f32 * self.cell;
        if x < self.scroll.0 {
            self.scroll.0 = (x - room / 4.0).max(0.0);
        } else if x > self.scroll.0 + room {
            self.scroll.0 = x - room * 0.75;
        }
    }

    /// The longest reach to the right among the rows in sight.
    pub fn reach(&self) -> f32 {
        let line = self.line_height();
        let first = (self.scroll.1 / line) as usize;
        let count = (self.height / line) as usize + 1;
        let lines = self.editor.lines.iter().skip(first).take(count);
        let widest = lines.map(|l| crate::cells::width(l)).max().unwrap_or(0);
        let room = self.columns();
        (widest + 2).saturating_sub(room) as f32 * self.cell
    }

    pub fn show(&mut self, shown: bool) -> Action {
        if self.kind != Kind::Markdown || !self.ready() || self.shown == shown {
            return Action::None;
        }
        if shown && self.editor.text().len() > PAGE_BYTES {
            self.told = Some(t!("This file is too large for the view.").into());
            return Action::Redraw;
        }
        // Stay at about the same place of the text.
        let share = self.down() / self.depth().max(1.0);
        self.shown = shown;
        self.drag = Drag::None;
        self.link = None;
        self.sync();
        self.scroll_to(share * self.depth());
        self.look_up();
        Action::Redraw
    }

    /// Text arrived from the clipboard.
    pub fn pasted(&mut self, text: &str) {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        if let Some(search) = self.search.as_mut().filter(|s| s.on) {
            let line = text.lines().next().unwrap_or("");
            search.field.insert(line);
            self.look_up();
            self.nearest();
        } else if !self.shown && self.writable() && self.ready() && self.card.is_none() {
            self.editor.insert(&text);
            self.reveal();
        }
    }
}

/// The file an address means that stands in a file of `dir`; `None` for
/// everything that is not on this machine.
pub fn near(dir: &Path, address: &str) -> Option<PathBuf> {
    let address = address.split(['#', '?']).next().unwrap_or("");
    if address.is_empty() || address.starts_with("//") {
        return None;
    }
    if address.starts_with("file://") {
        return niwoe_folder::uri::to_path(address);
    }
    let head = address.split('/').next().unwrap_or("");
    if head.contains(':') {
        return None;
    }
    let escaped = format!("file:///{address}");
    let path = niwoe_folder::uri::to_path(&escaped);
    let plain = path.as_deref().and_then(|p| p.strip_prefix("/").ok());
    Some(match address.starts_with('/') {
        true => path?,
        false => dir.join(plain.unwrap_or(Path::new(address))),
    })
}

#[cfg(test)]
#[path = "app_tests.rs"]
pub mod tests;
