//! The state of one "Öffnen" dialog and what the pointer does in it: the
//! folder being browsed, the view (list or grid), scrolling, the filter
//! menu, the place being typed (Ctrl+L), and the texts that change with
//! the choice. Drawing reads this; nothing here talks to Wayland.

use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use niwoe_tokens::FileDialog;

use super::content::{Columns, Content, Mode};
use super::layout::{Footer, Layout, Rect, Target};
use super::sidebar::{self, Row};
use crate::files::browser::{Browser, Outcome, Sort};
use crate::files::filter::Filter;
use crate::files::places::Place;
use crate::files::worker::App;
use crate::files::{format, uri};
use crate::portal::{Answer, Options};

const D: FileDialog = FileDialog::DEFAULT;
/// Two presses on the same item within this many milliseconds open it.
const DOUBLE_CLICK_MS: u32 = 400;

/// What the window has to do after an event.
#[derive(Debug, PartialEq)]
pub enum Action {
    None,
    Redraw,
    /// Read the folder: send the listing job of this generation.
    List(u64),
    Answer(Answer),
    /// Move the window (the press was on the title).
    Move,
}

/// One step of the path bar.
#[derive(Debug, Clone, PartialEq)]
pub struct Crumb {
    pub label: Box<str>,
    pub path: PathBuf,
    pub rect: Rect,
}

/// Texts that follow the state, made when it changes.
#[derive(Debug, Default)]
pub struct Texts {
    pub accept: String,
    pub accept_on: bool,
    pub filter: String,
    pub note: String,
    pub summary: String,
    pub facts_title: String,
    pub facts_kind: String,
    pub facts: Vec<(&'static str, String)>,
    pub facts_mime: Option<(Arc<str>, bool)>,
    /// The grid's caption over the files ("DATEIEN · 8").
    pub files_caps: String,
}

pub struct Dialog {
    pub title: String,
    /// Saving and "Öffnen mit" show only a word and "Abbrechen" yet
    /// (plan, steps 5 and 8).
    pub placeholder: Option<&'static str>,
    label: String,
    pub browser: Browser,
    pub mode: Mode,
    pub layout: Layout,
    pub content: Content,
    pub footer: Footer,
    pub columns: Columns,
    pub side: Vec<Row>,
    pub places: Vec<Place>,
    pub app: Option<App>,
    pub scroll: f32,
    pub hover: Target,
    pub pressed: Target,
    pub menu: Option<Vec<Rect>>,
    pub location: Option<String>,
    /// The typed place is selected whole: typing replaces it (Ctrl+L).
    pub location_all: bool,
    pub crumbs: Vec<Crumb>,
    pub texts: Texts,
    last_click: Option<(usize, u32)>,
    home: PathBuf,
}

pub const CANCEL: &str = "Abbrechen";
pub const HIDDEN: &str = "Versteckte Dateien";

impl Dialog {
    pub fn new(title: String, options: &Options, home: PathBuf) -> Dialog {
        let mut filters: Vec<Filter> = options.filters.clone();
        let filter = match &options.current_filter {
            Some(current) => match filters.iter().position(|f| f == current) {
                Some(i) => Some(i),
                None => {
                    filters.insert(0, current.clone());
                    Some(0)
                }
            },
            None if !filters.is_empty() => Some(0),
            None => None,
        };
        filters.truncate(crate::files::filter::MAX);
        let start = options
            .current_folder
            .as_ref()
            .map(|bytes| PathBuf::from(std::ffi::OsStr::from_bytes(bytes)))
            .filter(|dir| dir.is_absolute() && dir.is_dir())
            .unwrap_or_else(|| home.clone());
        let mut browser = Browser::new(start, Arc::from(filters), filter);
        browser.multiple = options.multiple;
        browser.folders_only = options.directory;
        let label = match options.accept_label.as_deref().map(|l| l.replace('_', "")) {
            Some(l) if !l.trim().is_empty() => l,
            _ if options.directory => "Auswählen".into(),
            _ => "Öffnen".into(),
        };
        Dialog {
            title,
            placeholder: None,
            label,
            browser,
            mode: Mode::List,
            layout: Layout::default(),
            content: Content::default(),
            footer: Footer::default(),
            columns: Columns::new(0.0, false),
            side: Vec::new(),
            places: Vec::new(),
            app: None,
            scroll: 0.0,
            hover: Target::None,
            pressed: Target::None,
            menu: None,
            location: None,
            location_all: false,
            crumbs: Vec::new(),
            texts: Texts::default(),
            last_click: None,
            home,
        }
    }

    pub fn resize(&mut self, width: i32, height: i32) {
        self.layout = Layout::new(width, height);
        self.relayout();
    }

    /// Lay out everything that depends on the listing, size and texts.
    pub fn relayout(&mut self) {
        self.refresh_texts();
        let note = !self.texts.note.is_empty();
        let pill = |name: &str| {
            niwoe_ui::measure_text(name, D.small_size).0 as f32
                + (2 * D.crumb_pad + 2 * D.row_gap) as f32
                + D.crumb_icon as f32
                + D.card_pad as f32
        };
        self.content = Content::build(self.mode, self.layout.card, &self.browser, note, pill);
        self.columns = Columns::new(self.content.viewport.w, self.browser.multiple);
        self.scroll = self.scroll.clamp(0.0, self.content.max_scroll());
        let measure = |s: &str| niwoe_ui::measure_text(s, D.body_size).0 as f32;
        let filter_w = if self.browser.filters.is_empty() {
            0.0
        } else {
            // As drawn: pad, symbol, gap, name, gap, chevron, pad.
            let rest =
                2.0 * D.button_pad as f32 + (D.crumb_icon * 2 + 2) as f32 + 2.0 * D.card_pad as f32;
            (measure(&self.texts.filter) + rest + 1.0).min(D.menu_width as f32)
        };
        let toggle_w = D.toggle_width as f32 + D.card_pad as f32 * 1.5 + measure(HIDDEN);
        let cancel_w = measure(CANCEL) + 2.0 * D.button_pad as f32;
        let accept_w = measure(&self.texts.accept) + 2.0 * D.main_button_pad as f32;
        self.footer = self.layout.footer(filter_w, cancel_w, accept_w);
        self.footer.toggle.w = toggle_w;
        self.side = sidebar::rows(self.layout.sidebar_inner, self.app.is_some(), &self.places);
        self.crumbs = crumbs(&self.browser.dir, &self.home, self.layout.path);
        if self.menu.is_some() {
            self.menu = Some(self.menu_rows());
        }
    }

    fn menu_rows(&self) -> Vec<Rect> {
        let f = self.footer.filter;
        let h = D.menu_row as f32;
        let n = self.browser.filters.len();
        let top = f.y - D.card_pad as f32 - n as f32 * h - 2.0 * D.card_pad as f32;
        (0..n)
            .map(|i| {
                Rect::new(
                    f.x + D.card_pad as f32,
                    top + D.card_pad as f32 + i as f32 * h,
                    D.menu_width as f32 - 2.0 * D.card_pad as f32,
                    h,
                )
            })
            .collect()
    }

    fn refresh_texts(&mut self) {
        let b = &self.browser;
        let t = &mut self.texts;
        let count = b.accept_count();
        t.accept = if count > 1 && self.label == "Öffnen" {
            format!("{count} öffnen")
        } else if count > 1 {
            format!("{} ({count})", self.label)
        } else {
            self.label.clone()
        };
        t.accept_on = !matches!(b.accept(), Outcome::Nothing);
        t.filter = b
            .filter
            .and_then(|i| b.filters.get(i))
            .map(|f| f.name.clone())
            .unwrap_or_else(|| "Alle Dateien".into());
        t.note = if let Some(error) = &b.error {
            error.clone()
        } else if b.loading && b.visible.is_empty() {
            "Wird gelesen …".into()
        } else if b.filtered_out > 0 {
            let n = b.filtered_out;
            let files = if n == 1 { "Datei ist" } else { "Dateien sind" };
            format!("{n} {files} durch den Filter „{}“ ausgeblendet.", t.filter)
        } else if b.visible.is_empty() {
            "Dieser Ordner ist leer.".into()
        } else {
            String::new()
        };
        let files = b
            .visible
            .iter()
            .filter(|&&i| !b.entries[i as usize].dir)
            .count();
        t.files_caps = format!("DATEIEN · {files}");
        let (n, size) = b.chosen_sum();
        t.summary = if n > 1 {
            format!("{n} ausgewählt · zusammen {}", format::size(size))
        } else {
            String::new()
        };
        let place = place_name(&b.dir, &self.home);
        t.facts.clear();
        match b.focused() {
            Some(e) => {
                t.facts_title = e.name.to_string();
                t.facts_kind = e.kind.to_string();
                t.facts.push(("Größe", e.amount.to_string()));
                t.facts.push(("Geändert", e.date.to_string()));
                t.facts.push(("Ort", place));
                t.facts_mime = Some((Arc::clone(&e.mime), e.dir));
            }
            None => {
                t.facts_title = place;
                t.facts_kind = "Ordner".into();
                t.facts
                    .push(("Inhalt", format::count(b.visible.len() as u32)));
                t.facts_mime = None;
            }
        }
    }

    pub fn hit(&self, x: f64, y: f64) -> Target {
        let l = &self.layout;
        if self.placeholder.is_some() {
            return if l.close.contains(x, y) {
                Target::Close
            } else if self.footer.cancel.contains(x, y) {
                Target::Cancel
            } else if (y as f32) < l.title.h {
                Target::TitleBar
            } else {
                Target::None
            };
        }
        if let Some(menu) = &self.menu {
            return menu
                .iter()
                .position(|r| r.contains(x, y))
                .map_or(Target::None, Target::Menu);
        }
        let f = &self.footer;
        let fixed = [
            (l.close, Target::Close),
            (l.back, Target::Back),
            (l.forward, Target::Forward),
            (l.list, Target::List),
            (l.grid, Target::Grid),
            (f.filter, Target::Filter),
            (f.toggle, Target::Hidden),
            (f.cancel, Target::Cancel),
            (f.accept, Target::Accept),
        ];
        if let Some((_, t)) = fixed.iter().find(|(r, _)| r.contains(x, y)) {
            return *t;
        }
        if l.path.contains(x, y) {
            if self.location.is_some() {
                return Target::Location;
            }
            return self
                .crumbs
                .iter()
                .position(|c| c.rect.contains(x, y))
                .map_or(Target::None, Target::Crumb);
        }
        if let Some(v) = self.content.hit(x, y, self.scroll) {
            return Target::Item(v);
        }
        if self.content.head.contains(x, y) {
            let cx = x as f32 - self.content.head.x;
            let c = &self.columns;
            return Target::Head(if cx >= c.date_x + D.date_width as f32 {
                Sort::Size
            } else if cx >= c.date_x {
                Sort::Modified
            } else {
                Sort::Name
            });
        }
        if let Some(t) = sidebar::hit(&self.side, x, y) {
            return t;
        }
        if (y as f32) < l.title.h {
            return Target::TitleBar;
        }
        Target::None
    }

    pub fn pointer_moved(&mut self, x: f64, y: f64) -> bool {
        let target = self.hit(x, y);
        let changed = target != self.hover;
        self.hover = target;
        changed
    }

    pub fn pointer_left(&mut self) -> bool {
        let changed = self.hover != Target::None || self.pressed != Target::None;
        self.hover = Target::None;
        self.pressed = Target::None;
        changed
    }

    /// A press of the main button at (`x`, `y`) at `time` (ms).
    pub fn press(&mut self, x: f64, y: f64, time: u32, ctrl: bool, shift: bool) -> Action {
        let target = self.hit(x, y);
        if self.menu.is_some() && !matches!(target, Target::Menu(_)) {
            self.menu = None;
            return Action::Redraw;
        }
        match target {
            Target::TitleBar => Action::Move,
            Target::Item(v) => {
                let double = self
                    .last_click
                    .is_some_and(|(at, t)| at == v && time.wrapping_sub(t) < DOUBLE_CLICK_MS);
                self.location = None;
                if double && !ctrl && !shift {
                    self.last_click = None;
                    let outcome = self.browser.open(v);
                    return self.outcome(outcome);
                }
                self.last_click = Some((v, time));
                self.browser.click(v, ctrl, shift);
                self.refresh_texts();
                self.after_choice()
            }
            Target::None | Target::Location => Action::None,
            other => {
                self.pressed = other;
                Action::Redraw
            }
        }
    }

    pub fn release(&mut self, x: f64, y: f64) -> Action {
        let pressed = std::mem::take(&mut self.pressed);
        if pressed == Target::None {
            return Action::None;
        }
        if self.hit(x, y) != pressed {
            return Action::Redraw;
        }
        self.activate(pressed)
    }

    pub fn activate(&mut self, target: Target) -> Action {
        match target {
            Target::Close | Target::Cancel => Action::Answer(Answer::Cancelled),
            Target::Accept => {
                let outcome = self.browser.accept();
                self.outcome(outcome)
            }
            Target::Back => self
                .browser
                .back()
                .map_or(Action::Redraw, |g| self.listing(g)),
            Target::Forward => self
                .browser
                .forward()
                .map_or(Action::Redraw, |g| self.listing(g)),
            Target::Crumb(i) => match self.crumbs.get(i) {
                Some(c) if c.path != self.browser.dir => {
                    let path = c.path.clone();
                    self.go(path)
                }
                _ => Action::Redraw,
            },
            Target::Place(i) => match self.places.get(i) {
                Some(p) => {
                    let path = p.path.clone();
                    self.go(path)
                }
                None => Action::Redraw,
            },
            Target::List => self.set_mode(Mode::List),
            Target::Grid => self.set_mode(Mode::Grid),
            Target::Head(sort) => {
                self.browser.set_sort(sort);
                self.relayout();
                Action::Redraw
            }
            Target::Filter => {
                self.menu = Some(self.menu_rows());
                Action::Redraw
            }
            Target::Menu(i) => {
                self.menu = None;
                self.browser.set_filter(Some(i));
                self.relayout();
                Action::Redraw
            }
            Target::Hidden => {
                let show = !self.browser.show_hidden;
                self.browser.set_hidden(show);
                self.relayout();
                Action::Redraw
            }
            _ => Action::Redraw,
        }
    }

    pub fn set_mode(&mut self, mode: Mode) -> Action {
        self.mode = mode;
        self.relayout();
        self.reveal_focus();
        Action::Redraw
    }

    /// One wheel step is `dy` (positive: down).
    pub fn wheel(&mut self, dy: f64) -> bool {
        let before = self.scroll;
        self.scroll = (self.scroll + dy as f32).clamp(0.0, self.content.max_scroll());
        self.scroll != before
    }

    pub fn go(&mut self, dir: PathBuf) -> Action {
        self.location = None;
        let generation = self.browser.go(dir);
        self.listing(generation)
    }

    pub fn listing(&mut self, generation: u64) -> Action {
        self.scroll = 0.0;
        self.last_click = None;
        self.relayout();
        Action::List(generation)
    }

    pub fn outcome(&mut self, outcome: Outcome) -> Action {
        match outcome {
            Outcome::Enter(dir) => self.go(dir),
            Outcome::Choose(paths) => Action::Answer(Answer::Files {
                uris: paths.iter().map(|p| uri::from_path(p)).collect(),
            }),
            Outcome::Nothing => Action::Redraw,
        }
    }

    /// After the choice or focus changed: texts, buttons, scrolling.
    pub fn after_choice(&mut self) -> Action {
        self.relayout();
        self.reveal_focus();
        Action::Redraw
    }

    pub fn reveal_focus(&mut self) {
        if let Some(focus) = self.browser.focus {
            self.scroll = self.content.reveal(focus, self.scroll);
        }
    }

    /// The place whose folder is open, for the sidebar.
    pub fn current_place(&self) -> Option<usize> {
        self.places.iter().position(|p| p.path == self.browser.dir)
    }

    pub fn home(&self) -> &Path {
        &self.home
    }
}

/// What the place of `dir` is called: "Persönlicher Ordner" for home.
fn place_name(dir: &Path, home: &Path) -> String {
    if dir == home {
        return "Persönlicher Ordner".into();
    }
    dir.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "/".into())
}

/// The path bar's steps for `dir` inside `bar`: from home when below it,
/// else from the root; leading steps give way to "…" when they do not
/// fit.
pub fn crumbs(dir: &Path, home: &Path, bar: Rect) -> Vec<Crumb> {
    let mut steps: Vec<(Box<str>, PathBuf)> = Vec::new();
    let rest = if !home.as_os_str().is_empty() && dir.starts_with(home) {
        steps.push(("Persönlicher Ordner".into(), home.to_path_buf()));
        dir.strip_prefix(home).unwrap_or(Path::new(""))
    } else {
        steps.push(("/".into(), PathBuf::from("/")));
        dir.strip_prefix("/").unwrap_or(dir)
    };
    let mut path = steps[0].1.clone();
    for part in rest.components() {
        path.push(part);
        steps.push((part.as_os_str().to_string_lossy().into(), path.clone()));
    }
    let pad = D.crumb_pad as f32;
    let sep = D.crumb_icon as f32 + 2.0 * D.nav_gap as f32;
    let width = |label: &str| niwoe_ui::measure_text(label, D.body_size).0 as f32 + 2.0 * pad;
    let room = bar.w - 2.0 * D.switch_pad as f32;
    let mut first = 0;
    let total = |from: usize| -> f32 {
        let lead = if from > 0 { width("…") + sep } else { 0.0 };
        lead + steps[from..].iter().map(|(l, _)| width(l)).sum::<f32>()
            + sep * (steps.len() - from).saturating_sub(1) as f32
    };
    while first + 1 < steps.len() && total(first) > room {
        first += 1;
    }
    let h = D.crumb_height as f32;
    let y = bar.y + (bar.h - h) / 2.0;
    let mut x = bar.x + D.switch_pad as f32;
    let mut out = Vec::with_capacity(steps.len() - first + 1);
    if first > 0 {
        let w = width("…");
        out.push(Crumb {
            label: "…".into(),
            path: steps[first - 1].1.clone(),
            rect: Rect::new(x, y, w, h),
        });
        x += w + sep;
    }
    for (label, path) in steps.into_iter().skip(first) {
        let w = width(&label).min(bar.right() - x - D.switch_pad as f32);
        out.push(Crumb {
            label,
            path,
            rect: Rect::new(x, y, w, h),
        });
        x += w + sep;
    }
    out
}

#[cfg(test)]
#[path = "dialog_tests.rs"]
mod tests;
