//! The start menu of the compact layout in the running session: what it
//! lists, keys, pointer and the menu of the right mouse button. Searching
//! is the Hub's (`hub.rs`).

use niwoe_i18n::t;
use niwoe_ui::effect::Symbol;
use smithay_client_toolkit::seat::{keyboard::Keysym, pointer::PointerEventKind};
use wayland_client::QueueHandle;

use super::{NiwoeShell, RepaintReason};
use crate::hub_state::Target;
use crate::menu_card::{self, Ground, Line, Row};
use crate::start_menu::{self, Menu, Step, Stop};
use crate::start_view::{self, Layout};

/// Lines one step of the wheel moves the list of programs.
const WHEEL_LINES: usize = 3;

impl NiwoeShell {
    /// The start menu stands where the Hub at rest would.
    pub(crate) fn start_visible(&self) -> bool {
        crate::bar_place::compact() && self.hub_visible() && !self.hub_listing()
    }

    fn start_layout(&self) -> Layout {
        let (width, height) = self.launcher_content_size();
        let menu = &self.launcher.start;
        start_view::layout(width, height, menu, self.bar.pinned_apps.len())
    }

    /// List the programs anew; also when they or the hidden ones changed.
    pub(crate) fn list_start_programs(&mut self) {
        if !crate::bar_place::compact() {
            return;
        }
        let hidden = &self.launcher.hidden_execs;
        let (apps, lines) = start_menu::list(&self.launcher.state.apps, |app| hidden.contains(app));
        self.launcher.start.apps = apps;
        self.launcher.start.lines = lines;
        self.scroll_start_menu(0, false);
    }

    /// The menu opens: at its top, and the files used last are read.
    pub(crate) fn open_start_menu(&mut self) {
        self.launcher.start.user = user();
        self.launcher.start.scroll = 0;
        self.launcher.start.menu = None;
        self.list_start_programs();
        if !crate::bar_place::compact() || self.launcher.start.recent_rx.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(start_menu::recent_files());
            crate::wake::wake();
        });
        self.launcher.start.recent_rx = Some(rx);
    }

    /// The files used last, once a worker has read them.
    pub(crate) fn poll_recent_files(&mut self, qh: &QueueHandle<Self>) {
        use std::sync::mpsc::TryRecvError;
        let Some(rx) = self.launcher.start.recent_rx.as_ref() else {
            return;
        };
        match rx.try_recv() {
            Ok(files) => {
                self.launcher.start.recent_rx = None;
                if self.launcher.start.recent == files {
                    return;
                }
                // The stops behind them move; the selection stays on its own.
                let target = self.hub_selection_target();
                self.launcher.start.recent = files;
                if self.start_visible() {
                    self.reconcile_hub_selection(target);
                    self.draw_launcher(qh, RepaintReason::Ipc);
                }
            }
            Err(TryRecvError::Disconnected) => self.launcher.start.recent_rx = None,
            Err(TryRecvError::Empty) => {}
        }
    }

    /// Move the list by `lines`; false when it is at its end.
    fn scroll_start_menu(&mut self, lines: usize, back: bool) -> bool {
        let height = self.start_layout().list.height;
        let start = &mut self.launcher.start;
        let last = start_menu::last_scroll(&start.lines, height);
        let scroll = if back {
            start.scroll.saturating_sub(lines)
        } else {
            start.scroll + lines
        }
        .min(last);
        std::mem::replace(&mut start.scroll, scroll) != scroll
    }

    /// How many stops there are.
    pub(crate) fn start_stops(&self) -> usize {
        self.start_layout().order.len()
    }

    /// What the stop `index` opens.
    pub(crate) fn start_target(&self, index: usize) -> Option<Target> {
        let stop = self.start_layout().order.stop(index)?;
        self.launcher.start.target(stop, &self.launcher.state.apps)
    }

    /// A key on the menu; false leaves it to the Hub (typing, Return, Esc).
    pub(crate) fn start_key(&mut self, qh: &QueueHandle<Self>, key: Keysym) -> bool {
        if !self.start_visible() {
            return false;
        }
        if self.launcher.start.menu.is_some() {
            self.start_menu_key(qh, key);
            return true;
        }
        let step = match key {
            Keysym::Up => Step::Up,
            Keysym::Down => Step::Down,
            Keysym::Left => Step::Left,
            Keysym::Right => Step::Right,
            Keysym::Page_Up => Step::PageUp,
            Keysym::Page_Down => Step::PageDown,
            Keysym::Home => Step::Home,
            Keysym::End => Step::End,
            Keysym::Tab => Step::NextPart,
            Keysym::ISO_Left_Tab => Step::PreviousPart,
            Keysym::Menu => {
                if let Some(index) = self.hub.selected {
                    let layout = self.start_layout();
                    if let Some(rect) = layout.rect(&self.launcher.start, index) {
                        let at = (rect.x + rect.width / 2, rect.y + rect.height / 2);
                        self.open_program_menu(qh, index, at, true);
                    }
                }
                return true;
            }
            _ => return false,
        };
        let layout = self.start_layout();
        let shown = layout.first_shown(&self.launcher.start);
        let selected = layout.order.step(self.hub.selected, step, shown);
        self.hub.selected = Some(selected);
        if let Some(Stop::App(app)) = layout.order.stop(selected) {
            let start = &mut self.launcher.start;
            start.scroll =
                start_menu::scroll_to(&start.lines, start.scroll, app, layout.list.height);
        }
        self.launcher.hub_hovered = None;
        self.draw_launcher(qh, RepaintReason::Keyboard);
        true
    }

    pub(crate) fn start_menu_key(&mut self, qh: &QueueHandle<Self>, key: Keysym) {
        let Some(menu) = &mut self.launcher.start.menu else {
            return;
        };
        let now = menu.lit;
        // The rule between the two rows is stepped over.
        let other = Some(if now == Some(START) { PIN } else { START });
        match key {
            Keysym::Up | Keysym::ISO_Left_Tab | Keysym::Down | Keysym::Tab => menu.lit = other,
            Keysym::Return | Keysym::KP_Enter => {
                self.choose_program_menu(qh, now);
                return;
            }
            Keysym::Escape | Keysym::Menu => self.launcher.start.menu = None,
            _ => return,
        }
        self.draw_launcher(qh, RepaintReason::Keyboard);
    }

    pub(crate) fn start_pointer(
        &mut self,
        qh: &QueueHandle<Self>,
        event: &PointerEventKind,
        (x, y): (i32, i32),
    ) {
        if self.launcher.start.menu.is_some() {
            self.program_menu_pointer(qh, event, (x, y));
            return;
        }
        let hit = |shell: &Self| shell.start_layout().hit(&shell.launcher.start, x, y);
        match event {
            PointerEventKind::Motion { .. } => {
                let hovered = hit(self);
                if self.launcher.hub_hovered == hovered {
                    return;
                }
                self.launcher.hub_hovered = hovered;
            }
            PointerEventKind::Axis { vertical, .. } => {
                let moved = crate::hub_state::scroll_back(vertical.discrete, vertical.absolute)
                    .is_some_and(|back| self.scroll_start_menu(WHEEL_LINES, back));
                if !moved {
                    return;
                }
                self.launcher.hub_hovered = hit(self);
            }
            PointerEventKind::Press { button: 0x111, .. } => {
                if let Some(index) = hit(self) {
                    self.open_program_menu(qh, index, (x, y), false);
                }
                return;
            }
            PointerEventKind::Release { button: 0x110, .. } => {
                // As in the Hub: only a click that also began here.
                if !std::mem::take(&mut self.launcher.hub_press_armed) {
                    return;
                }
                if let Some(target) = hit(self).and_then(|index| self.start_target(index)) {
                    self.activate_hub_target(qh, target);
                }
                return;
            }
            _ => return,
        }
        self.draw_launcher(qh, RepaintReason::Pointer);
    }

    /// The program at the stop or row `index` of what the Hub shows.
    fn program_under(&self, index: usize) -> Option<(crate::panel::PinnedApp, Option<usize>)> {
        let (apps, pinned) = (&self.launcher.state.apps, &self.bar.pinned_apps);
        let target = self.hub_target(index)?;
        crate::hub_state::program_of(&target, apps, pinned)
    }

    /// The menu key in the Hub: the menu of what is selected.
    pub(crate) fn open_selected_menu(&mut self, qh: &QueueHandle<Self>) {
        let Some(index) = self.hub.selected else {
            return;
        };
        let size = self.launcher_content_size();
        let rect = if self.hub_listing() {
            crate::hub_view::search::result_rect(index, size, &self.hub_results(), index)
        } else {
            crate::hub_view::layout(size.0).tiles.get(index).copied()
        };
        if let Some(rect) = rect {
            let at = (rect.x + rect.width / 2, rect.y + rect.height / 2);
            self.open_program_menu(qh, index, at, true);
        }
    }

    pub(crate) fn open_program_menu(
        &mut self,
        qh: &QueueHandle<Self>,
        index: usize,
        (x, y): (i32, i32),
        keyboard: bool,
    ) {
        let Some((app, pin)) = self.program_under(index) else {
            return;
        };
        let (width, height) = self.launcher_content_size();
        let plan = menu_card::plan(&menu_lines(pin), None, i32::MAX);
        let room = (width as i32, height as i32);
        self.launcher.start.menu = Some(Menu {
            at: menu_card::within((x, y), (plan.width, plan.height), room),
            lit: keyboard.then_some(START),
            app,
            pin,
        });
        self.launcher.hub_hovered = Some(index);
        self.draw_launcher(qh, RepaintReason::Pointer);
    }

    pub(crate) fn program_menu_pointer(
        &mut self,
        qh: &QueueHandle<Self>,
        event: &PointerEventKind,
        (x, y): (i32, i32),
    ) {
        let Some(menu) = &mut self.launcher.start.menu else {
            return;
        };
        let lines = menu_lines(menu.pin);
        let (x, y) = (f64::from(x - menu.at.0), f64::from(y - menu.at.1));
        let hit = menu_card::plan(&lines, None, i32::MAX).hit(&lines, x, y);
        match event {
            PointerEventKind::Motion { .. } if menu.lit != hit => {
                menu.lit = hit;
                self.draw_launcher(qh, RepaintReason::Pointer);
            }
            PointerEventKind::Press { button: 0x110, .. } => {
                // This press belongs to the menu, not to what lies below it.
                self.launcher.hub_press_armed = false;
                self.choose_program_menu(qh, hit);
            }
            PointerEventKind::Press { .. } => {
                self.launcher.start.menu = None;
                self.draw_launcher(qh, RepaintReason::Pointer);
            }
            _ => {}
        }
    }

    /// Do what row `row` says; beside the rows the menu only closes.
    fn choose_program_menu(&mut self, qh: &QueueHandle<Self>, row: Option<usize>) {
        let Some(menu) = self.launcher.start.menu.take() else {
            return;
        };
        match (row, menu.pin) {
            (Some(START), _) => {
                self.start_pinned(qh, &menu.app);
                self.close_launcher_after_launch(qh, RepaintReason::Pointer);
                return;
            }
            (Some(PIN), None) => {
                self.bar.pinned_apps.push(menu.app);
                self.pins_changed(qh);
            }
            (Some(PIN), Some(pin)) if pin < self.bar.pinned_apps.len() => {
                self.bar.pinned_apps.remove(pin);
                self.pins_changed(qh);
            }
            _ => {}
        }
        // The stops moved under a selection made before; the rows of a
        // list stay where they are.
        if !self.hub_listing() {
            self.hub.selected = None;
        }
        self.launcher.hub_hovered = None;
        self.draw_launcher(qh, RepaintReason::Pointer);
    }

    /// Open a file with the program chosen for its kind.
    pub(crate) fn open_recent_file(&mut self, file: &std::path::Path) {
        let mut command = std::process::Command::new("xdg-open");
        command.arg(file);
        crate::spawn::detached_logged(command, "xdg-open");
    }

    /// The start menu's part of the card, under its search field.
    pub(crate) fn start_input(&self) -> Option<start_view::Input<'_>> {
        self.start_visible().then(|| start_view::Input {
            menu: &self.launcher.start,
            apps: &self.launcher.state.apps,
            pinned: &self.bar.pinned_apps,
            icons: &self.icon_cache,
            selected: self.hub.selected,
            hovered: self.launcher.hub_hovered,
            user: &self.launcher.start.user,
            armed: self.armed_power(),
            needed: self
                .power
                .session
                .restart
                .as_ref()
                .map(|need| need.action()),
            restart: self
                .power
                .session
                .restart
                .as_ref()
                .map(crate::session_menu::restart_note),
        })
    }

    pub(crate) fn draw_program_menu(&self, canvas: &mut [u8], width: u32, height: u32) {
        let Some(menu) = self.launcher.start.menu.as_ref() else {
            return;
        };
        if self.hub_visible() {
            let lines = menu_lines(menu.pin);
            let plan = menu_card::plan(&lines, None, i32::MAX);
            let area = niwoe_ui::Rect {
                x: menu.at.0,
                y: menu.at.1,
                width: plan.width,
                height: plan.height,
            };
            crate::glass_card::cast(canvas, (width, height), area, &self.theme);
            if let Some(card) = plan.paint(&lines, menu.lit, &self.theme, Ground::Card) {
                let size = (width as i32, height as i32);
                crate::context_menu::blit_over(canvas, size, &card, menu.at);
            }
        }
    }

    /// The power action that waits for its second click.
    fn armed_power(&self) -> Option<&str> {
        let (id, since) = self.power.armed.as_ref()?;
        (since.elapsed().as_millis() < crate::POWER_ARM_TIMEOUT_MS).then_some(id.as_str())
    }
}

/// The lines of a program's menu that can be chosen.
const START: usize = 0;
const PIN: usize = 2;

fn menu_lines(pin: Option<usize>) -> [Line<'static>; 3] {
    // Without a taskbar the pinned programs are the Hub's tiles.
    let label = match (pin.is_some(), crate::bar_place::compact()) {
        (true, true) => t!("Unpin from taskbar"),
        (true, false) => t!("Unpin from the Hub"),
        (false, true) => t!("Pin to taskbar"),
        (false, false) => t!("Pin to the Hub"),
    };
    [
        Line::Row(Row::new(Some(Symbol::Start), t!("Start"))),
        Line::Rule,
        Line::Row(Row::new(Some(Symbol::Bookmark), label)),
    ]
}

/// The full name, else the login name.
fn user() -> String {
    let own = niwoe_sys::account::Account::own();
    own.map_or_else(String::new, |own| own.shown())
}
