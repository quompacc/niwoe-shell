//! The programs of the taskbar in the running session: which there are, what
//! a click does, and the menu of the right mouse button.

use niwoe_i18n::t;
use wayland_client::QueueHandle;

use crate::bar_place::Along;
use crate::panel::PinnedApp;
use crate::status_notifier::DbusMenuEntry;
use crate::tasks::{self, Task, TaskClick};
use crate::wayland::screens::Screen;
use crate::wayland::shared_popup::{MenuOf, TaskChoice, TrayMenu};
use crate::wayland::{ClickAction, CommitReason, NiwoeShell, RepaintReason};
use niwoe_ui::effect::Symbol;

/// Windows the menu lists by title.
const LISTED_WINDOWS: usize = 6;

impl NiwoeShell {
    /// The programs a screen's bar shows: at the top only those with a
    /// minimised window or one that waits, or nobody would know of it.
    pub(crate) fn tasks_on(&self, screen: &Screen) -> Vec<Task> {
        let whole = crate::bar_place::compact();
        let view = self.compositor.view(&screen.name);
        let views = self.compositor.views.iter();
        let in_view: Vec<(&str, u8)> = views.map(|v| (v.output.as_str(), v.active)).collect();
        let windows = self.compositor.windows.iter();
        tasks::list(
            if whole { &self.bar.pinned_apps } else { &[] },
            windows.filter(|w| whole || w.minimized || w.waiting),
            &self.launcher.state.apps,
            tasks::Shown {
                output: &view.output,
                workspace: view.active,
                focused: self.compositor.focused_window_id.as_deref(),
                in_view: &in_view,
            },
        )
    }

    /// Load the symbols the taskbars need; those known are left alone, also
    /// the ones no icon was found for.
    pub(crate) fn warm_task_icons(&mut self) {
        let size = niwoe_tokens::Taskbar::DEFAULT.task_icon_size as u32;
        for index in 0..self.screens.len() {
            let tasks = self.tasks_on(&self.screens[index]);
            let names: Vec<&str> = tasks.iter().filter_map(|t| t.icon.as_deref()).collect();
            crate::output_scale::warm(&mut self.icon_cache, &names, size);
        }
    }

    /// The task last drawn at `index` on the screen under the pointer.
    fn task_at(&self, index: usize) -> Option<Task> {
        self.popup_screen()?.tasks.get(index).cloned()
    }

    pub(crate) fn click_task(&mut self, qh: &QueueHandle<Self>, index: usize) {
        let Some(task) = self.task_at(index) else {
            return;
        };
        match task.click() {
            TaskClick::Focus(id) => {
                self.niri_focus_window(&id);
            }
            TaskClick::Minimize(id) => self.minimize_window(&id),
            TaskClick::Start => self.start_task(qh, task.launch.as_ref()),
            TaskClick::Nothing => {}
        }
    }

    /// The middle mouse button: one more window.
    pub(crate) fn start_another(&mut self, qh: &QueueHandle<Self>, index: usize) {
        if let Some(task) = self.task_at(index) {
            self.start_task(qh, task.launch.as_ref());
        }
    }

    fn start_task(&mut self, qh: &QueueHandle<Self>, app: Option<&PinnedApp>) {
        if let Some(app) = app {
            self.start_pinned(qh, app);
        }
    }

    pub(crate) fn open_task_menu(&mut self, qh: &QueueHandle<Self>, index: usize) {
        let Some(task) = self.task_at(index) else {
            return;
        };
        let button = self.popup_screen().and_then(|screen| {
            let zone = screen
                .clicks
                .iter()
                .find(|zone| matches!(zone.action, ClickAction::Task(at) if at == index))?;
            Some((zone.rect.x, screen.panel.width as i32))
        });
        let (x, width) = button.unwrap_or_default();
        let gap = niwoe_tokens::Taskbar::DEFAULT.card_gap;
        let (entries, choices) = menu_of(&task);
        let card = crate::status_notifier_popup::size(&task.name, &entries).0 as i32;
        let left = x.clamp(gap, (width - card - gap).max(gap));
        self.bar.pointer.menu = Some(index);
        self.open_bar_menu(
            qh,
            TrayMenu {
                of: MenuOf::Task(choices),
                title: task.name,
                entries,
                along: Along::Left(left - crate::POPUP_SHADOW_PAD),
                hovered: None,
            },
        );
    }

    /// An entry of the menu on the shared layer was chosen.
    pub(crate) fn choose_menu_entry(&mut self, qh: &QueueHandle<Self>, entry: i32) {
        let Some(menu) = self.shared_popup.status_notifier_menu() else {
            return;
        };
        let choice = match &menu.of {
            MenuOf::Tray { service, menu_path } => {
                crate::status_notifier::activate_menu_item(
                    service.clone(),
                    menu_path.clone(),
                    entry,
                );
                return;
            }
            MenuOf::Task(choices) => usize::try_from(entry)
                .ok()
                .and_then(|entry| choices.get(entry).cloned()),
        };
        match choice {
            Some(TaskChoice::Focus(id)) => {
                self.niri_focus_window(&id);
            }
            Some(TaskChoice::Start(app)) => self.start_task(qh, Some(&app)),
            Some(TaskChoice::Minimize(ids)) => {
                for id in ids {
                    self.minimize_window(&id);
                }
            }
            Some(TaskChoice::Maximize(id)) => {
                self.niri_focus_window(&id);
                self.maximize_window(&id);
            }
            Some(TaskChoice::Pin(app)) => {
                self.bar.pinned_apps.push(app);
                self.pins_changed(qh);
            }
            Some(TaskChoice::Unpin(index)) => {
                if index < self.bar.pinned_apps.len() {
                    self.bar.pinned_apps.remove(index);
                    self.pins_changed(qh);
                }
            }
            Some(TaskChoice::Close(ids)) => {
                for id in ids {
                    self.niri_close_window(&id);
                }
            }
            None => {}
        }
    }

    /// Once, when coming from a taskbar that showed workspaces: what a click
    /// on one of them started gets pinned, and its workspaces are gone.
    pub(crate) fn pin_bound_programs(&mut self) {
        let apps = &self.launcher.state.apps;
        if apps.is_empty() {
            return;
        }
        let Some(bound) = self.workspace_settings.bound.take() else {
            return;
        };
        let new = tasks::unpinned(&bound.desktop_ids, &self.bar.pinned_apps, apps);
        tracing::info!("taskbar: {} programs of the workspaces pinned", new.len());
        if !new.is_empty() {
            self.bar.pinned_apps.extend(new);
            self.save_pinned_apps();
        }
        // Last: until this is written, the next start does it again.
        crate::workspace_settings::save(&self.workspace_settings.config);
    }

    pub(crate) fn pins_changed(&mut self, qh: &QueueHandle<Self>) {
        self.save_pinned_apps();
        let pinned = &self.bar.pinned_apps;
        crate::wayland::init::assets::warm_common(&mut self.icon_cache, pinned);
        self.warm_task_icons();
        self.draw_panel(qh, RepaintReason::Pointer);
    }

    /// The page "Layout": how windows lie.
    pub(crate) fn set_free_windows(&mut self, qh: &QueueHandle<Self>, free: bool) {
        use niwoe_config::{DesktopLayout, NiwoeConfig};
        if !crate::session_env::on_niwoe() {
            let layout = if free {
                DesktopLayout::CompactFree
            } else {
                DesktopLayout::Compact
            };
            return self.set_desktop_layout(qh, layout);
        }
        if crate::bar_place::set_side_by_side(!free) {
            // The compositor reads it there.
            NiwoeConfig::save_side_by_side(!free);
            self.draw_settings(qh, RepaintReason::Pointer);
        }
    }

    /// Lay the desktop out another way, at once and on every monitor.
    pub(crate) fn set_desktop_layout(
        &mut self,
        qh: &QueueHandle<Self>,
        layout: niwoe_config::DesktopLayout,
    ) {
        let before = crate::bar_place::layout();
        if !crate::bar_place::set(layout) {
            return;
        }
        tracing::info!("desktop layout: {}", layout.key());
        niwoe_config::NiwoeConfig::save_layout(layout);
        // What is open hangs from the bar's old edge.
        self.close_shared_popup(CommitReason::Input);
        self.close_calendar_popup(CommitReason::Input);
        self.close_workspace_popup(CommitReason::Input);
        for screen in &mut self.screens {
            crate::wayland::layers::place_panel(&screen.panel.layer);
            screen.glass.forget();
            screen.last_signature = None;
            screen.hover = None;
        }
        crate::wayland::render::configure_notification_layer(&self.surfaces.notification.layer);
        crate::niri_settings::sync_appearance(&self.theme);
        self.sync_outputs_kdl();
        // niri would leave them where nothing shows them.
        if !crate::bar_place::compact() && !crate::session_env::on_niwoe() {
            self.restore_all_windows();
        }
        let free = crate::bar_place::free_windows();
        let was_free = before == niwoe_config::DesktopLayout::CompactFree;
        if (free || was_free) && !crate::session_env::on_niwoe() {
            self.place_windows(free);
        }
        self.warm_task_icons();
        self.open_start_menu();
        // The bar's glass is measured where the bar is.
        self.request_wallpaper();
        self.draw_panel(qh, RepaintReason::Pointer);
        self.draw_settings(qh, RepaintReason::Pointer);
        self.draw_launcher(qh, RepaintReason::Pointer);
    }
}

/// The menu's rows and what each does, by the entry's id.
fn menu_of(task: &Task) -> (Vec<DbusMenuEntry>, Vec<TaskChoice>) {
    let mut entries = Vec::new();
    let mut choices = Vec::new();
    let mut row = |icon: Symbol, label: &str, choice: TaskChoice| {
        entries.push(DbusMenuEntry {
            icon: Some(icon),
            id: choices.len() as i32,
            label: label.to_string(),
            enabled: true,
            separator: false,
            depth: 0,
        });
        choices.push(choice);
    };
    for window in task.windows().take(LISTED_WINDOWS) {
        let title = Some(window.title.trim()).filter(|title| !title.is_empty());
        let label = title.unwrap_or(t!("Window"));
        row(Symbol::Window, label, TaskChoice::Focus(window.id.clone()));
    }
    let listed = task.windows().take(LISTED_WINDOWS).count();
    if let Some(app) = &task.launch {
        let (icon, label) = match listed {
            0 => (Symbol::Start, t!("Start")),
            _ => (Symbol::Plus, t!("New window")),
        };
        row(icon, label, TaskChoice::Start(app.clone()));
    }
    match (task.pin, &task.launch) {
        (Some(index), _) => row(
            Symbol::Bookmark,
            t!("Unpin from taskbar"),
            TaskChoice::Unpin(index),
        ),
        (None, Some(app)) => row(
            Symbol::Bookmark,
            t!("Pin to taskbar"),
            TaskChoice::Pin(app.clone()),
        ),
        (None, None) => {}
    }
    let here: Vec<String> = task.here.iter().map(|window| window.id.clone()).collect();
    if let [only] = &here[..] {
        row(
            Symbol::Maximize,
            t!("Maximize or restore"),
            TaskChoice::Maximize(only.clone()),
        );
    }
    if !here.is_empty() {
        row(Symbol::Minus, t!("Minimize"), TaskChoice::Minimize(here));
    }
    let ids: Vec<String> = task.windows().map(|window| window.id.clone()).collect();
    match ids.len() {
        0 => {}
        1 => row(Symbol::Close, t!("Close window"), TaskChoice::Close(ids)),
        _ => row(
            Symbol::Close,
            t!("Close all windows"),
            TaskChoice::Close(ids),
        ),
    }
    if listed > 0 {
        entries.insert(listed, line());
    }
    (entries, choices)
}

/// A line between rows of a menu.
fn line() -> DbusMenuEntry {
    DbusMenuEntry {
        id: -1,
        icon: None,
        label: String::new(),
        enabled: false,
        separator: true,
        depth: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tasks::TaskWindow;

    fn task(windows: usize, pin: Option<usize>, known: bool) -> Task {
        Task {
            name: "Editor".into(),
            icon: None,
            pin,
            launch: known.then(|| PinnedApp {
                label: "Editor".into(),
                program: "editor".into(),
                args: Vec::new(),
                terminal: false,
                icon_name: None,
            }),
            here: (0..windows)
                .map(|n| TaskWindow {
                    id: n.to_string(),
                    title: format!("File {n}"),
                })
                .collect(),
            elsewhere: Vec::new(),
            away: Vec::new(),
            active: None,
            waiting: None,
        }
    }

    #[test]
    fn every_row_leads_to_its_own_choice_and_all_fit() {
        for windows in [0, 1, 3, 20] {
            for (pin, known) in [(None, true), (Some(0), true), (None, false)] {
                let (entries, choices) = menu_of(&task(windows, pin, known));
                let ids: Vec<i32> = entries
                    .iter()
                    .filter(|entry| !entry.separator)
                    .map(|entry| entry.id)
                    .collect();
                assert_eq!(ids, (0..choices.len() as i32).collect::<Vec<_>>());
                let title = "Programm";
                let hit = |y| crate::status_notifier_popup::hit_item(title, &entries, 40.0, y);
                let height = crate::status_notifier_popup::size(title, &entries).1;
                let last = (0..height).rev().find_map(|y| hit(f64::from(y)));
                assert_eq!(last, ids.last().copied(), "{windows} windows");
            }
        }
    }

    #[test]
    fn pinning_and_closing_follow_the_task() {
        let has = |task: &Task, wanted: fn(&TaskChoice) -> bool| menu_of(task).1.iter().any(wanted);
        let pinned = task(0, Some(2), true);
        assert!(has(&pinned, |c| matches!(c, TaskChoice::Unpin(2))));
        assert!(!has(&pinned, |c| matches!(c, TaskChoice::Close(_))));
        let running = task(9, None, true);
        assert!(has(&running, |c| matches!(c, TaskChoice::Pin(_))));
        // All of them, not only those the menu lists.
        assert!(has(
            &running,
            |c| matches!(c, TaskChoice::Close(ids) if ids.len() == 9)
        ));
    }
}
