//! The page "Datensicherung" and the event loop: clicks, news from the
//! workers, and the minute's look at what is due.

use super::*;
use crate::backup::{self, folder::Purpose, Action, Follow};
use crate::settings_view::SettingsCategory;

impl NiwoeShell {
    pub(crate) fn backup_action(&mut self, qh: &QueueHandle<Self>, action: Action) {
        let follow = action.run();
        self.take_backup_view();
        self.settings.control_center_nav.widget_focus = None;
        match follow {
            Follow::Nothing => {
                self.launcher.dirty = true;
                self.draw_launcher(qh, RepaintReason::Pointer);
            }
            // The Hub is in front of every window, so it makes room.
            Follow::Pick(purpose) => {
                self.close_launcher_after_launch(qh, RepaintReason::Pointer);
                let title = match purpose {
                    Purpose::Place { .. } => t!("Folder for the backup"),
                    Purpose::LeaveOut => t!("Leave out a folder"),
                };
                backup::folder::pick(purpose, title);
            }
            // xdg-open takes the address for a web page.
            Follow::Network => {
                self.close_launcher_after_launch(qh, RepaintReason::Pointer);
                let (program, args) =
                    crate::default_apps::pick_file_manager_at("network:///".into());
                if let Some(command) = crate::launcher::app_command(&program, &args, false) {
                    crate::spawn::detached_logged(command, &program);
                }
            }
            Follow::Open(path) => self.show_folder(qh, &path),
        }
    }

    /// Another part of the page begins at its top.
    fn take_backup_view(&mut self) {
        let new = backup::view();
        let old = std::mem::replace(&mut self.settings.backup, new);
        let part = |view: &backup::View| std::mem::discriminant(&view.step);
        if part(&old) != part(&self.settings.backup) {
            self.settings.form = Default::default();
        }
    }

    fn show_folder(&mut self, qh: &QueueHandle<Self>, folder: &std::path::Path) {
        self.close_launcher_after_launch(qh, RepaintReason::Pointer);
        let mut command = std::process::Command::new("xdg-open");
        command.arg(folder);
        crate::spawn::detached_logged(command, "xdg-open");
    }

    pub(crate) fn poll_backup(&mut self, qh: &QueueHandle<Self>) {
        if let Some(folder) = backup::take_open() {
            self.show_folder(qh, &folder);
        }
        if backup::take_reopen() {
            self.open_settings_category(qh, SettingsCategory::Backup);
        }
        if backup::take_changed() {
            self.take_backup_view();
            if self.launcher.settings_open
                && self.effective_settings_category() == SettingsCategory::Backup
            {
                self.launcher.dirty = true;
                self.draw_launcher(qh, RepaintReason::Ipc);
            }
        }
    }

    pub(crate) fn tick_backup(&mut self, qh: &QueueHandle<Self>) {
        if let Some((title, body)) = backup::tick() {
            self.shell_notice(qh, (&title, &body));
        }
    }
}
