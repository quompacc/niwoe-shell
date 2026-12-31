//! What the window shows, without the window: the folder, the places, what
//! is typed and chosen. Input is in `act.rs`, drawing in `render.rs`.

use niwoe_scene::window::{self, Button, Buttons};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use niwoe_folder::browser::{Browser, View};
use niwoe_folder::crumbs::{place_name, Crumb};
use niwoe_folder::held::{key, Previews, Want};
use niwoe_folder::icons::Icons;
use niwoe_folder::places::Place;
use niwoe_folder::preview::Preview;
use niwoe_folder::worker::{Done, Worker};
use niwoe_folder::{format, Entry, Failure};
use niwoe_i18n::t;
use niwoe_scene::field::Field;
use niwoe_scene::kit::Rect;
use niwoe_tokens::Files;
use niwoe_ui::Scale;

use super::columns::Columns;
use super::connect::Near;
use super::halves::{self, Half};
use super::layout::{Grid, Layout, Row, Target};
use super::menu::Menu;
use super::work::{Errand, Work};
use crate::settings::{Order, Settings};
use niwoe_scene::columns::{self, Pull};

const M: Files = Files::DEFAULT;
/// Programs offered by name in "Öffnen mit"; the rest is one step away.
const PROGRAMS: usize = 7;

/// What the window has to do after some input.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    None,
    Redraw,
    /// The browser wants a new listing.
    Read,
    /// Those of both halves do.
    ReadBoth,
    /// Move the window with the pointer.
    Move,
    /// Minimise it, or let it fill the screen.
    Frame(Button),
    Open(Vec<PathBuf>),
    Window(PathBuf),
    Copy(String),
    Paste,
    /// Something outside of the window.
    Do(Errand),
    Close,
}

/// What the keyboard writes into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Typing {
    Search,
    /// A place typed over the path.
    Location,
}

pub struct App {
    /// The buttons of the window.
    pub frame: Buttons,
    pub home: PathBuf,
    pub settings: Settings,
    pub browser: Browser,
    /// The open half; answers of the threads name it.
    pub id: u32,
    pub other: Option<Box<Half>>,
    pub on_right: bool,
    /// How many there were.
    pub halves: u32,
    pub places: Vec<Place>,
    pub rows: Vec<Row>,
    pub side_scroll: f32,
    pub layout: Layout,
    pub crumbs: Vec<Crumb>,
    pub grid: Grid,
    pub scroll: f32,
    pub menu: Option<Menu>,
    pub search: Option<Field>,
    pub location: Option<Field>,
    pub typing: Option<Typing>,
    pub hover: Target,
    pub pressed: Target,
    /// The pointer is in the window: the buttons show.
    pub inside: bool,
    /// The frame around items: where it began and where it is, in the
    /// files' own coordinates.
    pub band: Option<((f32, f32), (f32, f32))>,
    /// Where on the scroll bar's handle it was taken.
    pub grip: Option<f32>,
    /// The edge of a column in hand, and when one was pressed last.
    pub pull: Option<Pull>,
    pub edge_pressed: Option<std::time::Instant>,
    pub clicked: Option<(usize, Instant)>,
    pub previews: Previews,
    /// One store for both halves.
    pub icons: Icons,
    /// Name, type and facts of the focused item, for the details.
    pub title: String,
    pub kind: String,
    pub facts: Vec<(&'static str, String)>,
    /// What an empty or unreadable folder says.
    pub note: Option<(String, String)>,
    pub work: Work,
    pub near: Near,
    size: (i32, i32),
    /// The screen's, for which previews are asked.
    scale: Scale,
}

impl App {
    pub fn new(settings: Settings, home: PathBuf, dir: PathBuf) -> App {
        App {
            frame: Buttons::default(),
            home,
            browser: halves::browser(&settings, dir),
            settings,
            id: 0,
            other: None,
            on_right: false,
            halves: 0,
            places: Vec::new(),
            rows: Vec::new(),
            side_scroll: 0.0,
            layout: Layout::default(),
            crumbs: Vec::new(),
            grid: Grid::default(),
            scroll: 0.0,
            menu: None,
            search: None,
            location: None,
            typing: None,
            hover: Target::None,
            pressed: Target::None,
            inside: false,
            band: None,
            grip: None,
            pull: None,
            edge_pressed: None,
            clicked: None,
            previews: Previews::default(),
            icons: Icons::default(),
            title: String::new(),
            kind: String::new(),
            facts: Vec::new(),
            note: None,
            work: Work::default(),
            near: Near::default(),
            size: (0, 0),
            scale: Scale::ONE,
        }
    }

    pub fn resize(&mut self, width: i32, height: i32) {
        self.size = (width, height);
        self.work.context = None;
        self.arrange();
    }

    /// Lay everything out again and keep the scroll in its bounds.
    pub fn arrange(&mut self) {
        if self.other.is_some() {
            self.swap();
            self.lay(false);
            self.swap();
        }
        self.lay(true);
        self.side_scroll = self.side_scroll.clamp(0.0, self.side_most());
        if let Some(menu) = &self.menu {
            self.menu = Some(match menu.columns {
                Some(at) => self.columns_menu(at),
                None => self.new_menu(),
            });
        }
        self.arrange_card();
        self.describe();
    }

    /// Lay out one half; `open`: the one whose file the facts show.
    fn lay(&mut self, open: bool) {
        let s = &self.settings;
        let searching = self.search.is_some();
        let (w, h) = self.size;
        self.layout = Layout::new(w, h, s.list, s.details, searching, self.part(), self.frame);
        if !open {
            self.layout.details = Rect::default();
        }
        let count = self.browser.visible.len();
        let area = self.layout.files;
        self.grid = if s.list {
            Grid::rows(area, count)
        } else {
            Grid::tiles(area, s.tiles, count)
        };
        self.scroll = self.scroll.clamp(0.0, self.grid.most());
        self.crumbs = match self.browser.view {
            View::Trash => vec![Crumb {
                label: t!("Trash").into(),
                path: self.browser.dir.clone(),
                rect: self.layout.path,
            }],
            View::Recent => vec![Crumb {
                label: t!("Recently used").into(),
                path: self.browser.dir.clone(),
                rect: self.layout.path,
            }],
            _ if self.in_net() => self.net_crumbs(),
            _ => self.path_crumbs(),
        };
        self.note = self.empty_note();
    }

    pub fn new_menu(&self) -> Menu {
        let folder = self.takes_files();
        Menu::new(
            &self.layout,
            &self.settings,
            folder,
            !self.work.undo.is_empty(),
            self.other.is_some(),
        )
    }

    /// The choice of columns, its right upper corner at `at`.
    pub fn columns_menu(&self, at: (f32, f32)) -> Menu {
        Menu::of_columns(at, (self.layout.width, self.layout.height))
    }

    pub fn side_most(&self) -> f32 {
        let end = self.rows.last().map_or(0.0, |r| r.rect().bottom());
        (end + M.side_top as f32 - self.layout.side.h).max(0.0)
    }

    pub fn set_places(&mut self, places: Vec<Place>) {
        self.near.mounted = places;
        self.join_places();
    }

    /// Which place is open: the folder itself, or the one it lies in.
    pub fn place_shown(&self) -> Option<usize> {
        if matches!(self.browser.view, View::Recent | View::Trash) {
            return None;
        }
        let dir = &self.browser.dir;
        self.places.iter().position(|p| p.path == *dir)
    }

    pub fn window_title(&self) -> String {
        match &self.browser.view {
            View::Recent => t!("Recently used").into(),
            View::Trash => t!("Trash").into(),
            _ => self
                .net_name(&self.browser.dir)
                .unwrap_or_else(|| place_name(&self.browser.dir, &self.home)),
        }
    }

    /// Answers of the worker; whether something to see changed.
    pub fn done(&mut self, done: Done) -> bool {
        match done {
            Done::Listed {
                generation,
                entries,
                last,
                error,
                ..
            } => {
                if !self.browser.receive(generation, entries, last, error) {
                    return false;
                }
                self.arrange();
                if last {
                    if let Some(vis) = self.browser.focus {
                        self.scroll = self.grid.reveal(vis, self.scroll);
                    }
                }
            }
            Done::Counted {
                generation, counts, ..
            } => {
                if !self.browser.counted(generation, counts) {
                    return false;
                }
                self.describe();
            }
            Done::Setup { places, .. } | Done::Places { places } => self.set_places(places),
            Done::Preview {
                key, px, preview, ..
            } => {
                self.previews.arrived(key, px, preview);
                self.describe();
            }
            Done::Icon { of, size, image } => self.icons.arrived(of, size, image),
            Done::Apps { choices, .. } => {
                let found = choices.recommended.iter().chain(&choices.others);
                let found = found.take(PROGRAMS).map(|p| (p.id.clone(), p.name.clone()));
                self.programs_known(found.collect());
            }
            _ => return false,
        }
        true
    }

    /// The box a tile's picture has to fill, in the screen's pixels: one
    /// for every width of the window, so a resize keeps what is there.
    pub fn tile_px(&self, scale: Scale) -> u32 {
        scale.len(M.tiles[self.settings.tiles.min(2)] as u32 * 3 / 2)
    }

    pub fn details_px(&self, scale: Scale) -> u32 {
        scale.len(M.details_picture.max(M.details) as u32)
    }

    /// The size of the icons on tiles.
    pub fn tile_icon(&self) -> u32 {
        M.tile_icons[self.settings.tiles.min(2)]
    }

    /// Ask for the icons the next picture lacks.
    pub fn want_icons(&mut self, worker: &Worker, scale: Scale) {
        let size = match self.settings.list {
            true => M.row_icon,
            false => self.tile_icon(),
        };
        let shown = self.grid.visible(self.scroll);
        let shown = shown.filter_map(|vis| self.browser.entry(vis));
        self.icons
            .want(worker, shown.map(Entry::icon), scale.len(size));
        if self.layout.details.w > 0.0 {
            let one = self.browser.focused().map_or("folder", Entry::icon);
            let size = scale.len(M.details_icon);
            self.icons.want(worker, std::iter::once(one), size);
        }
    }

    /// The previews the next picture lacks.
    pub fn wanted(&mut self, scale: Scale) -> Vec<Want> {
        if std::mem::replace(&mut self.scale, scale) != scale {
            self.describe();
        }
        self.previews.listing(self.browser.generation);
        // Fewer kept than shown would be asked for over and over.
        self.previews.in_sight = self.grid.visible(self.scroll).len() + 1;
        let (tile_px, details_px) = (self.tile_px(scale), self.details_px(scale));
        let dir = self.browser.dir.clone();
        let mut out = Vec::new();
        let mut ask = |previews: &mut Previews, e: &Entry, px: u32| {
            let key = key(&dir, e);
            if !e.dir && previews.want(key, px) {
                out.push(Want {
                    key,
                    path: e.path_in(&dir),
                    mime: Arc::clone(&e.mime),
                    mtime: e.mtime,
                    size: e.size,
                    px,
                });
            }
        };
        if !self.settings.list {
            // The newest question is answered first: ask from the end.
            for vis in self.grid.visible(self.scroll).rev() {
                if let Some(e) = self.browser.entry(vis) {
                    ask(&mut self.previews, e, tile_px);
                }
            }
        }
        if self.layout.details.w > 0.0 {
            if let Some(e) = self.browser.focused() {
                ask(&mut self.previews, e, details_px);
            }
        }
        out
    }

    /// The texts of the details and of an empty folder.
    pub fn describe(&mut self) {
        let b = &self.browser;
        self.facts.clear();
        let (count, size) = b.chosen_sum();
        if count > 1 {
            self.title = t!("{count} selected", count = count);
            self.kind.clear();
            if size > 0 {
                self.facts.push((t!("Size"), format::size(size)));
            }
        } else if let Some(e) = b.focused() {
            self.title = e.name.to_string();
            self.kind = e.kind.to_string();
            if !e.amount.is_empty() {
                let label = if e.dir { t!("Content") } else { t!("Size") };
                self.facts.push((label, e.amount.to_string()));
            }
            let k = key(&b.dir, e);
            let px = self.details_px(self.scale);
            if let Some(Preview::Image { width, height, .. }) = self.previews.get(k, px) {
                if *width > 0 {
                    let text = format!("{width} × {height}");
                    self.facts.push((t!("Dimensions"), text));
                }
            }
            if !e.date.is_empty() {
                self.facts.push((t!("Changed"), e.date.to_string()));
            }
            if !e.place.is_empty() {
                self.facts.push((t!("Location"), e.place.to_string()));
            }
        } else {
            self.title = self.window_title();
            self.kind = match b.unknown() {
                true => String::new(),
                false => format::count(b.visible.len() as u32),
            };
        }
        self.note = self.empty_note();
    }

    fn empty_note(&self) -> Option<(String, String)> {
        let b = &self.browser;
        let net = self.in_net() && b.view == View::Folder;
        let name = place_name(&b.dir, &self.home);
        let plain = |s: &str| (s.to_owned(), String::new());
        match &b.error {
            Some(Failure::Denied) => Some((
                t!("No access to “{name}”", name = name),
                t!("This folder belongs to another user.").into(),
            )),
            Some(Failure::Gone) => Some((
                t!("“{name}” no longer exists", name = name),
                t!("The folder was deleted or moved.").into(),
            )),
            Some(Failure::Other(text)) => Some(plain(text)),
            None if !b.visible.is_empty() => None,
            None if b.loading && net => Some(plain(t!("Looking around in the network …"))),
            None if b.loading => Some(plain(t!("Reading …"))),
            None if net => Some((
                t!("Nothing found in the network").into(),
                t!("A server can also be reached by its address.").into(),
            )),
            None => Some(match &b.view {
                View::Folder => plain(t!("This folder is empty")),
                View::Recent => plain(t!("No files used recently")),
                View::Trash => plain(t!("The trash is empty")),
                View::Search { .. } => plain(t!("Nothing found")),
            }),
        }
    }

    /// Bring the settings of the browser in line and keep them.
    pub fn keep_settings(&mut self) {
        self.settings.order = Order::of(self.browser.sort);
        self.settings.descending = self.browser.descending;
        self.alike();
        #[cfg(not(test))]
        self.settings.save();
    }

    /// What is under the pointer.
    pub fn hit(&self, x: f64, y: f64) -> Target {
        if let Some((card, _)) = self.work.cards.front() {
            return super::over::card_at(card, x, y);
        }
        if let Some(hit) = self.work.context.as_ref().and_then(|c| c.at(x, y)) {
            return hit.map_or(Target::EntryGround, Target::Entry);
        }
        if let Some(target) = self.task_at(x, y) {
            return target;
        }
        if let Some(menu) = &self.menu {
            if menu.rect.contains(x, y) {
                return menu.at(x, y).map_or(Target::MenuGround, Target::Choice);
            }
        }
        let l = &self.layout;
        if l.side.contains(x, y) {
            let y = y + f64::from(self.side_scroll);
            let hit = self.rows.iter().find(|r| r.rect().contains(x, y));
            return match hit {
                Some(Row::Place(i, _)) => Target::Place(*i),
                Some(Row::Recent(_)) => Target::Recent,
                Some(Row::Trash(_)) => Target::Trash,
                Some(Row::Browse(_)) => Target::Browse,
                _ => Target::Ground,
            };
        }
        for (target, r) in super::layout::BUTTONS.into_iter().zip(l.buttons) {
            if r.contains(x, y) {
                return target;
            }
        }
        if let Some(button) = window::at(l.frame, l.width, x, y) {
            return Target::Frame(button);
        }
        let beside = self.other.as_ref();
        if beside.is_some_and(|o| o.layout.half.contains(x, y)) {
            return Target::None;
        }
        if self.field_rect().is_some_and(|(_, r)| r.contains(x, y)) || l.search.contains(x, y) {
            return Target::Field;
        }
        if self.location.is_none() {
            if let Some(i) = self.crumbs.iter().position(|c| c.rect.contains(x, y)) {
                return Target::Crumb(i);
            }
        }
        if let Some(vis) = self.grid.at(x, y, self.scroll) {
            return Target::Item(vis);
        }
        if l.scrollbar().contains(x, y) && self.grid.most() > 0.0 {
            return Target::Scrollbar;
        }
        if l.heads.contains(x, y) {
            let (columns, x) = (self.columns(), x as f32 - l.heads.x);
            let edge = columns::edge_at(columns.edges(), x);
            return edge.map_or(Target::Head(columns.sort_at(x)), Target::Edge);
        }
        if l.files.contains(x, y) {
            return Target::Files;
        }
        Target::Ground
    }

    /// The columns of the list as they lie now.
    pub fn columns(&self) -> Columns {
        Columns::new(
            self.layout.heads.w,
            &self.settings.columns,
            &self.settings.widths,
        )
    }

    /// The field with the keyboard and where its text is.
    pub fn field_rect(&self) -> Option<(Typing, Rect)> {
        let typing = self.typing?;
        let r = match typing {
            Typing::Search => self.layout.search,
            Typing::Location => self.layout.path,
        };
        Some((typing, r))
    }

    pub fn field_mut(&mut self) -> Option<&mut Field> {
        match self.typing? {
            Typing::Search => self.search.as_mut(),
            Typing::Location => self.location.as_mut(),
        }
    }

    /// Whether the buttons over the files show. Those of the window always do.
    pub fn buttons_show(&self) -> bool {
        self.inside || self.menu.is_some() || self.search.is_some() || self.location.is_some()
    }

    /// `text` typed as a place: `~` is home, else relative to the folder.
    pub fn typed_place(&self, text: &str) -> PathBuf {
        let text = text.trim();
        if let Some(path) = niwoe_folder::uri::to_path(text) {
            return path;
        }
        match text.strip_prefix('~') {
            Some(rest) if rest.is_empty() || rest.starts_with('/') => {
                self.home.join(rest.trim_start_matches('/'))
            }
            _ => self.browser.dir.join(Path::new(text)),
        }
    }
}
