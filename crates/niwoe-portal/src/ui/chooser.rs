//! "Öffnen mit" (board 07): the state of the dialog, where its parts lie
//! and what pointer and keys do. The programs come from the worker
//! (`files::choices`); a program from the store is installed by
//! `files::install`. Drawing is in `render_chooser.rs`.

use niwoe_i18n::{mark, t, tr};
use niwoe_tokens::FileDialog;

use super::dialog::Action;
use super::dialog_keys::Key;
use super::layout::{Rect, Target};
use crate::files::choices::{Choices, Program};
use crate::portal::Answer;

const D: FileDialog = FileDialog::DEFAULT;
/// Programs shown under "Trotzdem öffnen mit" before "Alle Programme".
const FEW: usize = 3;
pub const OPEN: &str = mark!("Open");

/// What "Trotzdem öffnen mit" shows before "Alle Programme": the text
/// editors (they show any file's content), else the first few.
fn few(rest: &[Program]) -> usize {
    match rest.iter().take_while(|p| p.reads_text).count() {
        0 => FEW.min(rest.len()),
        n => n.min(FEW),
    }
}

/// A part of the scrolled list.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Item {
    Caps(&'static str),
    /// A program by its place in [`Chooser::program`].
    Program(usize),
    ShowAll,
    StoreCard,
    /// "Kein Programm für diesen Dateityp installiert."
    Info,
    Offer(usize),
    MoreStore,
}

/// An installation under way or failed; `line` is its second line.
#[derive(Debug, Clone, PartialEq)]
pub struct Installing {
    pub offer: usize,
    pub package: String,
    pub fraction: f64,
    pub error: Option<String>,
    pub done: bool,
    pub line: String,
}

impl Installing {
    /// Move to `fraction`, or end; the line follows.
    pub fn set(&mut self, fraction: f64, done: bool, error: Option<String>) {
        self.fraction = fraction;
        self.done = done;
        self.line = match (&error, done) {
            (Some(e), _) => e.clone(),
            (None, true) => t!("Installed").into(),
            (None, false) => t!(
                "Installing … {percent}%",
                percent = (fraction * 100.0).round()
            ),
        };
        self.error = error;
    }
}

/// The texts that are not names, made when the data changes (not while
/// drawing).
#[derive(Debug, Default, PartialEq)]
pub struct Lines {
    /// Under the file's name: "PDF-Dokument · aus Firefox".
    pub file: String,
    pub store: String,
    pub info: String,
    pub always: String,
    pub always_note: String,
}

#[derive(Debug, Default)]
pub struct Chooser {
    pub file_name: String,
    pub mime: String,
    /// The IDs the app sent (again with UpdateChoices).
    pub sent: Vec<String>,
    /// What the user chose last time (from the portal).
    pub last: Option<String>,
    pub data: Option<Choices>,
    pub selected: Option<usize>,
    pub offer: usize,
    pub show_all: bool,
    pub always: bool,
    pub installing: Option<Installing>,
    pub lines: Lines,
    /// Laid out: the list's area, its items (content coordinates), its
    /// height and scrolling; the switch and the store card's place.
    pub area: Rect,
    pub items: Vec<(Item, Rect)>,
    pub height: f32,
    pub scroll: f32,
    pub file_row: Rect,
    pub toggle: Rect,
    /// The footer: its line, the key hints, "Abbrechen", "Öffnen".
    pub footer: Rect,
    pub cancel: Rect,
    pub accept: Rect,
}

impl Chooser {
    pub fn new(file_name: String, mime: String, sent: Vec<String>) -> Chooser {
        Chooser {
            file_name,
            mime,
            sent,
            ..Chooser::default()
        }
    }

    /// The `i`th program shown: recommended, others, then the rest when
    /// shown (in a type without programs: the first few of the rest).
    pub fn program(&self, i: usize) -> Option<&Program> {
        let d = self.data.as_ref()?;
        let rest = if self.show_all {
            d.rest.len()
        } else if d.any() {
            0
        } else {
            few(&d.rest)
        };
        d.recommended
            .iter()
            .chain(d.others.iter())
            .chain(d.rest.iter().take(rest))
            .nth(i)
    }

    pub fn programs(&self) -> usize {
        (0..).take_while(|&i| self.program(i).is_some()).count()
    }

    /// New programs from the worker: keep the choice by ID.
    pub fn set_data(&mut self, data: Choices) {
        let chosen = self
            .selected
            .and_then(|i| self.program(i))
            .map(|p| p.id.clone())
            .or_else(|| self.last.clone());
        self.data = Some(data);
        self.selected = chosen
            .and_then(|id| {
                (0..self.programs()).find(|&i| self.program(i).is_some_and(|p| p.id == id))
            })
            .or_else(|| self.data.as_ref().filter(|d| d.any()).map(|_| 0));
    }

    /// Write [`Lines`] for the data and the asking program's name.
    pub fn write_lines(&mut self, app: Option<&str>) {
        let Some(d) = self.data.as_ref() else {
            self.lines = Lines {
                file: self.mime.clone(),
                ..Lines::default()
            };
            return;
        };
        let files = d.files();
        let examples: Vec<&str> = d.store.iter().take(2).map(|o| o.name.as_str()).collect();
        self.lines = Lines {
            file: match app {
                Some(app) => t!("{kind} · from {app}", kind = d.kind, app = app),
                None => d.kind.clone(),
            },
            store: if examples.is_empty() {
                t!("Apps for {files}", files = files)
            } else {
                t!(
                    "Apps for {files}, such as {examples}",
                    files = files,
                    examples = examples.join(", ")
                )
            },
            info: t!(
                "Only an app that knows the type can open {kind} ({short}).",
                kind = d.kind,
                short = d.short
            ),
            always: t!("Always use for {files}", files = files),
            always_note: t!(
                "Changes the default app “{kind}” in the settings",
                kind = d.short
            ),
        };
    }

    /// Lay out the list for a window of `w`×`h`.
    pub fn place(&mut self, w: f32, h: f32) {
        let pad = D.pad as f32;
        let top = D.title_bar_height as f32;
        let row = D.app_row as f32;
        self.file_row = Rect::new(pad, top, w - 2.0 * pad, row);
        let footer = D.footer_height as f32;
        let any = self.data.as_ref().is_some_and(Choices::any);
        let toggle_h = if any { row } else { 0.0 };
        self.toggle = Rect::new(pad, h - footer - toggle_h, w - 2.0 * pad, toggle_h);
        self.footer = Rect::new(0.0, h - footer, w, footer);
        let button_h = D.button_height as f32;
        let measure = |s: &str| niwoe_ui::measure_text(s, D.body_size).0 as f32;
        let accept_w = if any {
            measure(tr(OPEN)) + 2.0 * D.main_button_pad as f32
        } else {
            0.0
        };
        let button_y = self.footer.middle() - button_h / 2.0;
        self.accept = Rect::new(w - pad - accept_w, button_y, accept_w, button_h);
        let cancel_w = measure(tr(super::dialog::CANCEL)) + 2.0 * D.button_pad as f32;
        let gap = if any { D.button_gap as f32 } else { 0.0 };
        self.cancel = Rect::new(self.accept.x - gap - cancel_w, button_y, cancel_w, button_h);
        let y0 = self.file_row.bottom() + D.content_gap as f32;
        self.area = Rect::new(pad, y0, w - 2.0 * pad, (self.toggle.y - y0).max(0.0));
        let mut items = Vec::new();
        let mut y = 0.0;
        let width = self.area.w;
        let mut push = |item: Item, height: f32, y: &mut f32| {
            items.push((item, Rect::new(0.0, *y, width, height)));
            *y += height;
        };
        let caps =
            niwoe_scene::draw::line_height(D.caps_size) + (D.caps_above + D.caps_below) as f32;
        let link = D.nav_height as f32;
        let gap = D.row_gap as f32;
        let Some(d) = self.data.as_ref() else {
            self.items = items;
            self.height = 0.0;
            return;
        };
        let (n_rec, n_oth) = (d.recommended.len(), d.others.len());
        if any {
            if n_rec > 0 {
                push(Item::Caps(t!("RECOMMENDED")), caps, &mut y);
                for i in 0..n_rec {
                    push(Item::Program(i), row + gap, &mut y);
                }
            }
            let shown_rest = if self.show_all { d.rest.len() } else { 0 };
            if n_oth + shown_rest > 0 {
                push(Item::Caps(t!("OTHER APPS")), caps, &mut y);
                for i in n_rec..n_rec + n_oth + shown_rest {
                    push(Item::Program(i), row + gap, &mut y);
                }
            }
            if !self.show_all && !d.rest.is_empty() {
                push(Item::ShowAll, link, &mut y);
            }
            push(Item::Caps(t!("MORE IN THE STORE")), caps, &mut y);
            push(Item::StoreCard, D.store_card as f32, &mut y);
        } else {
            push(Item::Info, D.store_card as f32 + gap, &mut y);
            if !d.store.is_empty() {
                push(Item::Caps(t!("FROM THE STORE · SIGNED")), caps, &mut y);
                for i in 0..d.store.len() {
                    push(Item::Offer(i), row + gap, &mut y);
                }
            }
            push(Item::MoreStore, link, &mut y);
            let shown = if self.show_all {
                d.rest.len()
            } else {
                few(&d.rest)
            };
            if shown > 0 {
                push(Item::Caps(t!("OPEN ANYWAY WITH")), caps, &mut y);
                for i in 0..shown {
                    push(Item::Program(i), row + gap, &mut y);
                }
                if !self.show_all && d.rest.len() > shown {
                    push(Item::ShowAll, link, &mut y);
                }
            }
        }
        self.items = items;
        self.height = y;
        self.scroll = self.scroll.clamp(0.0, self.max_scroll());
    }

    pub fn max_scroll(&self) -> f32 {
        (self.height - self.area.h).max(0.0)
    }

    /// The install pill of offer row `r` (content coordinates).
    pub fn pill_of(r: Rect) -> Rect {
        let h = D.pill_small_height as f32;
        let w =
            niwoe_ui::measure_text(t!("Install"), D.body_size).0 as f32 + 2.0 * D.button_pad as f32;
        Rect::new(
            r.right() - D.row_pad as f32 - w,
            r.y + (r.h - D.row_gap as f32 - h) / 2.0,
            w,
            h,
        )
    }

    /// What is under (`x`, `y`) inside the list.
    pub fn hit(&self, x: f64, y: f64) -> Target {
        if self.toggle.contains(x, y) {
            return Target::Always;
        }
        if !self.area.contains(x, y) {
            return Target::None;
        }
        let (cx, cy) = (
            x - self.area.x as f64,
            y - self.area.y as f64 + self.scroll as f64,
        );
        for (item, r) in &self.items {
            if !r.contains(cx, cy) {
                continue;
            }
            return match *item {
                Item::Program(i) => Target::App(i),
                Item::Offer(i) if Chooser::pill_of(*r).contains(cx, cy) => Target::Offer(i),
                Item::Offer(_) => Target::None,
                Item::ShowAll => Target::ShowAll,
                Item::StoreCard | Item::MoreStore => Target::StoreLink,
                Item::Caps(_) | Item::Info => Target::None,
            };
        }
        Target::None
    }

    /// The answer for the chosen program.
    pub fn answer(&self) -> Option<Answer> {
        let p = self.program(self.selected?)?;
        let always = self
            .always
            .then(|| self.data.as_ref().map(|d| d.mime.clone()));
        Some(Answer::App {
            choice: p.id.clone(),
            always: always.flatten(),
        })
    }

    /// The store's search for this type ("Programme für PDF-Dokumente").
    pub fn store_query(&self) -> String {
        let d = self.data.as_ref();
        d.map(|d| d.short.clone())
            .unwrap_or_else(|| self.mime.clone())
    }

    /// Up and Down move the choice; Enter opens or installs.
    pub fn key(&mut self, key: Key) -> Action {
        let any = self.data.as_ref().is_some_and(Choices::any);
        let offers = self.data.as_ref().map_or(0, |d| d.store.len());
        match key {
            Key::Escape => Action::Answer(Answer::Cancelled),
            Key::Up | Key::Down if !any && offers > 0 && self.selected.is_none() => {
                self.offer = match key {
                    Key::Up => self.offer.saturating_sub(1),
                    _ => (self.offer + 1).min(offers - 1),
                };
                Action::Redraw
            }
            Key::Up | Key::Down => {
                let n = self.programs();
                if n == 0 {
                    return Action::None;
                }
                let at = self.selected.unwrap_or(0);
                let next = match key {
                    Key::Up => at.saturating_sub(1),
                    _ => (at + 1).min(n - 1),
                };
                self.selected = Some(next);
                self.reveal(next);
                Action::Redraw
            }
            Key::Enter => match self.answer() {
                Some(answer) => Action::Answer(answer),
                None if offers > 0 => self.install(self.offer),
                None => Action::None,
            },
            _ => Action::None,
        }
    }

    /// Scroll so program `i` shows.
    fn reveal(&mut self, i: usize) {
        let Some((_, r)) = self.items.iter().find(|(it, _)| *it == Item::Program(i)) else {
            return;
        };
        if r.y < self.scroll {
            self.scroll = r.y;
        } else if r.bottom() > self.scroll + self.area.h {
            self.scroll = (r.bottom() - self.area.h).min(self.max_scroll());
        }
    }

    /// Start installing offer `i` (once at a time).
    pub fn install(&mut self, i: usize) -> Action {
        if self.installing.as_ref().is_some_and(|x| x.error.is_none()) {
            return Action::None;
        }
        let Some(offer) = self.data.as_ref().and_then(|d| d.store.get(i)) else {
            return Action::None;
        };
        let package = offer.package.clone();
        self.offer = i;
        let mut installing = Installing {
            offer: i,
            package: package.clone(),
            fraction: 0.0,
            error: None,
            done: false,
            line: String::new(),
        };
        installing.set(0.0, false, None);
        self.installing = Some(installing);
        Action::Install(package)
    }

    pub fn wheel(&mut self, dy: f64) -> bool {
        let before = self.scroll;
        self.scroll = (self.scroll + dy as f32).clamp(0.0, self.max_scroll());
        self.scroll != before
    }
}

#[cfg(test)]
#[path = "chooser_tests.rs"]
mod tests;
